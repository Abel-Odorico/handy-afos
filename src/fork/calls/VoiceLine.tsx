import React from "react";
import { useTranslation } from "react-i18next";
import { Mic, MicOff } from "lucide-react";
import { commands, type VoiceState } from "@/bindings";
import { Button } from "@/components/ui/Button";

/** Whether the user's own voice is being recorded, and the switch for it. */
export const VoiceLine: React.FC<{ voice: VoiceState }> = ({ voice }) => {
  const { t } = useTranslation();
  const on = voice === "recording" || voice === "recording_unchecked";
  const Icon = on ? Mic : MicOff;
  return (
    <div className="flex items-center gap-2 text-xs text-ink-2">
      <Icon size={14} className={`shrink-0 ${on ? "text-error" : ""}`} />
      <p className="flex-1 min-w-0">{t(`fork.calls.voice.${voice}`)}</p>
      {/* Muted in the call: unmuting there is what turns it on. */}
      {voice !== "muted" && (
        <Button
          size="sm"
          variant="secondary"
          className="shrink-0"
          onClick={() => commands.forkCallSetVoice(!on)}
        >
          {t(on ? "fork.calls.voice.turnOff" : "fork.calls.voice.turnOn")}
        </Button>
      )}
    </div>
  );
};
