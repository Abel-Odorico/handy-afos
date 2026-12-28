// Shares the whole screen from a page in Chrome, as Meet does, and looks at it.
const page = Bun.serve({ port: 8123, fetch: () => new Response("<title>share</title>hi", { headers: { "content-type": "text/html" } }) });
const tmp = process.env.RUNNER_TEMP!;
const chrome = Bun.spawn(["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "--no-first-run", "--no-default-browser-check", "--use-mock-keychain",
  "--auto-select-desktop-capture-source=" + (process.argv[2] ?? "Entire screen"), "--remote-debugging-port=9333", "--user-data-dir=" + tmp + "/chrome-share", ...process.argv.slice(3), "http://localhost:8123/"],
  { stdout: Bun.file(tmp + "/chrome.log"), stderr: Bun.file(tmp + "/chrome.err") });
let ws: string | undefined;
for (let i = 0; i < 40 && !ws; i++) { await Bun.sleep(1000); try { const l: any = await (await fetch("http://127.0.0.1:9333/json")).json(); ws = l.find((t: any) => t.type === "page" && t.url.includes("8123"))?.webSocketDebuggerUrl; } catch {} }
console.log("chrome", (await (await fetch("http://127.0.0.1:9333/json/version")).json()).Browser);
const s = new WebSocket(ws!); await new Promise((r) => (s.onopen = r));
let id = 0;
const run = (expression: string) => new Promise<any>((r) => { const n = ++id; s.addEventListener("message", (m) => { const d = JSON.parse(m.data as string); if (d.id === n) r(d.result?.exceptionDetails?.exception?.description ?? d.result?.result?.value); }); s.send(JSON.stringify({ id: n, method: "Runtime.evaluate", params: { expression, userGesture: true, awaitPromise: true, returnByValue: true } })); setTimeout(() => r("timeout"), 40000); });
console.log("CHROME share", Date.now() / 1000, await run(`(async()=>{window.st=await navigator.mediaDevices.getDisplayMedia({video:true});const v=window.v=document.createElement('video');v.srcObject=st;v.muted=true;await v.play();await new Promise(r=>setTimeout(r,4000));const t=st.getVideoTracks()[0];return JSON.stringify([t.label,t.getSettings()])})()`));
console.log("CHROME sees", await run(`(()=>{const c=document.createElement('canvas');c.width=v.videoWidth;c.height=v.videoHeight;const x=c.getContext('2d');x.drawImage(v,0,0);const p=x.getImageData(0,0,c.width,c.height).data;let r=0,g=0,k=0;for(let i=0;i<p.length;i+=4){if(p[i]>200&&p[i+1]<80&&p[i+2]<80)r++;if(p[i+1]>200&&p[i]<130&&p[i+2]<130)g++;if(p[i]+p[i+1]+p[i+2]<10)k++}return 'red='+r+' green='+g+' black='+k+' of '+c.width+'x'+c.height})()`));
console.log("FRAME-BEGIN\n" + (await run(`(()=>{const c=document.createElement('canvas');c.width=v.videoWidth;c.height=v.videoHeight;c.getContext('2d').drawImage(v,0,0);return c.toDataURL('image/jpeg',0.6).split(',')[1].replace(/(.{200})/g,'$1\\n')})()`)) + "\nFRAME-END");
console.log("CHROME stop", Date.now() / 1000, await run(`st.getTracks().forEach(t=>t.stop()),'ok'`));
await Bun.sleep(2000); chrome.kill(); page.stop(true); process.exit(0);
