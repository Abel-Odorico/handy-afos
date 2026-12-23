//! CoreAudio: which processes are using audio (macOS 14.2+, no permission
//! needed), and a tap on everything the computer plays (asks for "System
//! Audio Recording" the first time). Handy links CoreAudio weakly, so nothing
//! here may run before `supported()` says so.

use anyhow::{bail, Result};
use objc2::{rc::Retained, runtime::AnyClass, AnyThread};
use objc2_core_audio::*;
use objc2_core_audio_types::{AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSNumber, NSObject, NSString};
use std::ffi::{c_void, CStr};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use super::tracker::{identify, AudioUse};

const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;
/// Seconds of audio the tap holds while the recorder is busy.
const RING_SECONDS: usize = 10;

pub fn supported() -> bool {
    // Arrived together with the process list and AudioHardwareCreateProcessTap.
    AnyClass::get(c"CATapDescription").is_some()
}

fn address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn check(status: i32, what: &str) -> Result<()> {
    if status != 0 {
        bail!("CoreAudio could not {what} (status {status})");
    }
    Ok(())
}

/// Reads a fixed-size property.
///
/// # Safety
/// `T` must be the plain C type CoreAudio documents for `selector`.
unsafe fn get<T: Copy>(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Result<T> {
    let mut value = std::mem::MaybeUninit::<T>::zeroed();
    let mut size = std::mem::size_of::<T>() as u32;
    let status = AudioObjectGetPropertyData(
        object,
        NonNull::from(&address(selector)),
        0,
        std::ptr::null(),
        NonNull::from(&mut size),
        NonNull::new_unchecked(value.as_mut_ptr().cast()),
    );
    check(status, "read a property")?;
    Ok(value.assume_init())
}

fn process_objects() -> Result<Vec<AudioObjectID>> {
    let address = address(kAudioHardwarePropertyProcessObjectList);
    let mut size = 0u32;
    // SAFETY: plain property reads; `size` bounds what is written.
    unsafe {
        check(
            AudioObjectGetPropertyDataSize(
                SYSTEM,
                NonNull::from(&address),
                0,
                std::ptr::null(),
                NonNull::from(&mut size),
            ),
            "list audio processes",
        )?;
        let mut ids =
            vec![0 as AudioObjectID; size as usize / std::mem::size_of::<AudioObjectID>()];
        if ids.is_empty() {
            return Ok(ids);
        }
        check(
            AudioObjectGetPropertyData(
                SYSTEM,
                NonNull::from(&address),
                0,
                std::ptr::null(),
                NonNull::from(&mut size),
                NonNull::new_unchecked(ids.as_mut_ptr().cast()),
            ),
            "list audio processes",
        )?;
        ids.truncate(size as usize / std::mem::size_of::<AudioObjectID>());
        Ok(ids)
    }
}

#[link(name = "proc")]
unsafe extern "C" {
    fn proc_pidpath(pid: i32, buffer: *mut c_void, size: u32) -> i32;
}

/// The bundle id of the app this process runs inside of. Helpers may have an
/// id that says nothing about their app, or none.
fn owner(pid: i32) -> Option<String> {
    // PROC_PIDPATHINFO_MAXSIZE
    let mut path = [0u8; 4096];
    // SAFETY: writes at most the given size.
    let length = unsafe { proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
    let path = std::str::from_utf8(path.get(..usize::try_from(length).ok()?)?).ok()?;
    let app = &path[..path.find(".app/")? + ".app".len()];
    NSBundle::bundleWithPath(&NSString::from_str(app))?
        .bundleIdentifier()
        .map(|id| id.to_string())
}

/// The processes using the microphone or the speakers now, Handy aside.
pub fn audio_uses() -> Result<Vec<AudioUse>> {
    let me = std::process::id() as i32;
    let mut uses = Vec::new();
    for id in process_objects()? {
        // SAFETY: the documented types. A process that just quit is an error,
        // and is skipped.
        unsafe {
            let running =
                |selector| get::<u32>(id, selector).is_ok_and(|running: u32| running != 0);
            let input = running(kAudioProcessPropertyIsRunningInput);
            let output = running(kAudioProcessPropertyIsRunningOutput);
            if !input && !output {
                continue;
            }
            let Ok(pid) = get::<i32>(id, kAudioProcessPropertyPID) else {
                continue;
            };
            if pid == me {
                continue;
            }
            // CoreAudio hands over a retained CFString, which is an NSString.
            let mut bundle_id = get::<*mut NSString>(id, kAudioProcessPropertyBundleID)
                .ok()
                .and_then(|name| Retained::from_raw(name))
                .map(|name| name.to_string())
                .unwrap_or_default();
            if identify(&bundle_id).is_none() {
                bundle_id = owner(pid).unwrap_or(bundle_id);
            }
            uses.push(AudioUse {
                bundle_id,
                input,
                output,
            });
        }
    }
    Ok(uses)
}

/// Handy's own audio process, left out of the tap so its sounds aren't
/// recorded. `None` until Handy has used audio.
fn own_process() -> Option<AudioObjectID> {
    let me = std::process::id() as i32;
    process_objects()
        .ok()?
        .into_iter()
        // SAFETY: a pid_t property.
        .find(|id| unsafe { get::<i32>(*id, kAudioProcessPropertyPID) }.is_ok_and(|p| p == me))
}

/// What the audio thread writes into.
struct Shared {
    ring: rtrb::Producer<f32>,
    callbacks: std::sync::Arc<AtomicU64>,
}

/// Everything the computer plays, as mono at `rate`.
pub struct SystemTap {
    tap: AudioObjectID,
    device: AudioObjectID,
    proc_id: AudioDeviceIOProcID,
    /// Owned; freed after the IO proc is destroyed.
    shared: *mut Shared,
    ring: rtrb::Consumer<f32>,
    callbacks: std::sync::Arc<AtomicU64>,
    pub rate: usize,
}

// SAFETY: `shared` belongs to the audio thread until Drop, whichever thread
// that runs on; CoreAudio's calls work from any thread.
unsafe impl Send for SystemTap {}

impl SystemTap {
    /// May block for as long as macOS shows its permission question.
    pub fn open() -> Result<Self> {
        if !supported() {
            bail!("Recording the computer's sound needs macOS 14.2 or newer");
        }
        static INSTANCE: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "Handy call recorder {}.{}",
            std::process::id(),
            INSTANCE.fetch_add(1, Ordering::Relaxed)
        );
        let excluded: Vec<_> = own_process().into_iter().map(NSNumber::new_u32).collect();
        let excluded = NSArray::from_retained_slice(&excluded);
        let (_, consumer) = rtrb::RingBuffer::new(1);
        let callbacks = std::sync::Arc::new(AtomicU64::new(0));
        // Built up in place: from here on, Drop undoes whatever succeeded.
        let mut this = Self {
            tap: 0,
            device: 0,
            proc_id: None,
            shared: std::ptr::null_mut(),
            ring: consumer,
            callbacks: std::sync::Arc::clone(&callbacks),
            rate: 0,
        };

        // SAFETY: `supported` checked the class and functions exist. Objects
        // outlive the calls that borrow them, and out-pointers are valid.
        unsafe {
            let description = CATapDescription::initStereoGlobalTapButExcludeProcesses(
                CATapDescription::alloc(),
                &excluded,
            );
            description.setName(&NSString::from_str(&name));
            description.setPrivate(true);
            description.setMuteBehavior(CATapMuteBehavior::Unmuted);
            check(
                AudioHardwareCreateProcessTap(Some(&description), &mut this.tap),
                "tap the computer's sound",
            )?;
            let format: AudioStreamBasicDescription = get(this.tap, kAudioTapPropertyFormat)?;
            if format.mSampleRate < 8000.0 || format.mBitsPerChannel != 32 {
                bail!("Unexpected format for the computer's sound");
            }
            this.rate = format.mSampleRate as usize;

            let properties = aggregate_properties(&name, &description.UUID().UUIDString());
            // SAFETY: NSDictionary and CFDictionary are toll-free bridged.
            let properties: &CFDictionary =
                &*(Retained::as_ptr(&properties) as *const CFDictionary);
            check(
                AudioHardwareCreateAggregateDevice(properties, NonNull::from(&mut this.device)),
                "create the recording device",
            )?;

            let (ring, consumer) = rtrb::RingBuffer::new(this.rate * RING_SECONDS);
            this.ring = consumer;
            this.shared = Box::into_raw(Box::new(Shared { ring, callbacks }));
            check(
                AudioDeviceCreateIOProcID(
                    this.device,
                    Some(io_proc),
                    this.shared.cast(),
                    NonNull::from(&mut this.proc_id),
                ),
                "set up the recording",
            )?;
            check(
                AudioDeviceStart(this.device, this.proc_id),
                "start recording the computer's sound",
            )?;
        }
        Ok(this)
    }

    /// Everything captured since the last call.
    pub fn read(&mut self) -> Vec<f32> {
        let n = self.ring.slots();
        match self.ring.read_chunk(n) {
            Ok(chunk) => chunk.into_iter().collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Goes up while the tap delivers, silence included.
    pub fn callbacks(&self) -> u64 {
        self.callbacks.load(Ordering::Relaxed)
    }

    /// Whether the output now runs at another rate, so the tap must be redone.
    pub fn rate_changed(&self) -> bool {
        // SAFETY: the documented type of the tap's format.
        unsafe { get::<AudioStreamBasicDescription>(self.tap, kAudioTapPropertyFormat) }
            .is_ok_and(|f| f.mSampleRate as usize != self.rate)
    }
}

impl Drop for SystemTap {
    fn drop(&mut self) {
        // SAFETY: each id is one this value created; the IO proc is gone
        // before the state it writes into is freed.
        unsafe {
            if self.proc_id.is_some() {
                AudioDeviceStop(self.device, self.proc_id);
                AudioDeviceDestroyIOProcID(self.device, self.proc_id);
            }
            if self.device != 0 {
                AudioHardwareDestroyAggregateDevice(self.device);
            }
            if self.tap != 0 {
                AudioHardwareDestroyProcessTap(self.tap);
            }
            if !self.shared.is_null() {
                drop(Box::from_raw(self.shared));
            }
        }
    }
}

fn key(key: &CStr) -> Retained<NSString> {
    NSString::from_str(&key.to_string_lossy())
}

/// A private device holding only the tap: no output device in it, so it keeps
/// working when the user switches between speakers and headphones.
fn aggregate_properties(
    name: &str,
    tap_uid: &NSString,
) -> Retained<NSDictionary<NSString, NSObject>> {
    let yes = NSNumber::new_bool(true);
    let (uid_key, drift_key) = (
        key(kAudioSubTapUIDKey),
        key(kAudioSubTapDriftCompensationKey),
    );
    let tap: Retained<NSDictionary<NSString, NSObject>> = NSDictionary::from_slices(
        &[&*uid_key, &*drift_key],
        &[tap_uid as &NSObject, &yes as &NSObject],
    );
    let taps = NSArray::from_retained_slice(&[tap]);
    let name = NSString::from_str(name);
    let keys = [
        key(kAudioAggregateDeviceNameKey),
        key(kAudioAggregateDeviceUIDKey),
        key(kAudioAggregateDeviceTapListKey),
        key(kAudioAggregateDeviceTapAutoStartKey),
        key(kAudioAggregateDeviceIsPrivateKey),
    ];
    let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
    NSDictionary::from_slices(
        &keys,
        &[
            &name as &NSObject,
            &name as &NSObject,
            &taps as &NSObject,
            &yes as &NSObject,
            &yes as &NSObject,
        ],
    )
}

/// Runs on CoreAudio's real-time thread: no locks, no allocation.
unsafe extern "C-unwind" fn io_proc(
    _device: AudioObjectID,
    _now: NonNull<AudioTimeStamp>,
    input: NonNull<AudioBufferList>,
    _input_time: NonNull<AudioTimeStamp>,
    _output: NonNull<AudioBufferList>,
    _output_time: NonNull<AudioTimeStamp>,
    client: *mut c_void,
) -> i32 {
    // SAFETY: `client` is the Shared made in `open`, freed only after this
    // proc is destroyed, and only this thread uses it mutably.
    let shared = &mut *client.cast::<Shared>();
    shared.callbacks.fetch_add(1, Ordering::Relaxed);
    let list = input.as_ptr();
    let count = (*list).mNumberBuffers as usize;
    // SAFETY: the list holds `count` buffers after its header.
    let buffers = std::slice::from_raw_parts((&raw const (*list).mBuffers).cast(), count);
    let buffers: &[objc2_core_audio_types::AudioBuffer] = buffers;
    let frames_of = |b: &objc2_core_audio_types::AudioBuffer| {
        b.mDataByteSize as usize / 4 / (b.mNumberChannels as usize).max(1)
    };
    let usable = |b: &&objc2_core_audio_types::AudioBuffer| !b.mData.is_null();
    let Some(frames) = buffers.iter().filter(usable).map(frames_of).min() else {
        return 0;
    };
    let channels: usize = buffers
        .iter()
        .filter(usable)
        .map(|b| b.mNumberChannels as usize)
        .sum();
    if channels == 0 {
        return 0;
    }
    for frame in 0..frames {
        let mut sum = 0.0f32;
        for b in buffers.iter().filter(usable) {
            let n = b.mNumberChannels as usize;
            let data = b.mData.cast::<f32>();
            for c in 0..n {
                sum += *data.add(frame * n + c);
            }
        }
        // Full only if the recorder stalled for RING_SECONDS.
        let _ = shared.ring.push(sum / channels as f32);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_processes_using_audio() {
        assert!(supported());
        println!("{:?}", audio_uses().unwrap());
    }

    /// Needs the System Audio Recording permission and something playing:
    /// `afplay /System/Library/Sounds/Submarine.aiff` in a loop.
    #[test]
    #[ignore]
    fn the_tap_hears_what_the_computer_plays() {
        let mut tap = SystemTap::open().unwrap();
        println!("rate {}", tap.rate);
        std::thread::sleep(std::time::Duration::from_secs(5));
        println!("uses {:?}", audio_uses().unwrap());
        println!("own process {:?}", own_process());
        let samples = tap.read();
        let peak = samples.iter().fold(0.0f32, |a, s| a.max(s.abs()));
        println!(
            "{} samples in {} callbacks, peak {peak}",
            samples.len(),
            tap.callbacks()
        );
        assert!(samples.len() > tap.rate * 4);
        assert!(peak > 0.001);
    }
}
