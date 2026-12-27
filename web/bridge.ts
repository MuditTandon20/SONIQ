// Browser stand-in for the Tauri bridge: it answers the same commands and emits
// the same "state" events as src-tauri, so the desktop interface runs unchanged.
import type { Settings, View } from "../src/App";
import { weightsFor } from "./models";
import type { Reply, Request } from "./recognizer";
import { everydaySpelling, trimSilence } from "./speech";

const LIMIT_SECONDS = 120;

let settings: Settings = {
  model: "fast", compute_type: "int8", language: "en", microphone: "", shortcut: "",
  mode: "verbatim", remove_fillers: false, auto_insert: false, show_bar: false, vad: false,
  live_preview: false, terminology: "",
};
let view: View = {
  phase: "error", message: needsModel(), text: "", raw_text: "", partial: "", seconds: 0,
  inference_seconds: null, latency_seconds: null, model_load_seconds: null, inserted: false,
};
type Listener = (event: { payload: any }) => void;
const listeners: Record<string, Set<Listener>> = { state: new Set(), levels: new Set() };
let worker: Worker | undefined;
let rejectPending: ((cause: Error) => void) | undefined;
let recording: { stop: () => void; discard: () => void } | undefined;
// Every cancel or new session bumps this, so late results are dropped.
let session = 0;

function needsModel() {
  const { megabytes } = weightsFor(settings.model, settings.language);
  return `The speech model runs inside this tab. It downloads once (about ${megabytes} MB) and then stays in your browser cache.`;
}
function update(change: Partial<View>) {
  view = { ...view, ...change };
  listeners.state.forEach((listener) => listener({ payload: view }));
}
const cleared = {
  text: "", raw_text: "", partial: "", seconds: 0, inference_seconds: null, latency_seconds: null,
};
const ready = "Click the microphone, or play the sample clip. Audio never leaves this tab.";

function ask(request: Request, onProgress?: (loaded: number) => void) {
  return new Promise<Reply>((resolve, reject) => {
    rejectPending = reject;
    worker!.onmessage = ({ data }: MessageEvent<Reply>) => {
      if (data.type === "progress") onProgress?.(data.loaded);
      else if (data.type === "error") reject(new Error(data.message));
      else resolve(data);
    };
    worker!.onerror = (event) => reject(new Error(event.message || "The speech worker stopped."));
    worker!.postMessage(request);
  });
}

function stopWorker() {
  worker?.terminate();
  worker = undefined;
  rejectPending?.(new Error("Cancelled"));
  rejectPending = undefined;
}

async function load(message = "Loading the speech model…") {
  const current = ++session;
  const weights = weightsFor(settings.model, settings.language);
  stopWorker();
  worker = new Worker(new URL("./recognizer.ts", import.meta.url), { type: "module" });
  update({ phase: "loading", message, model_load_seconds: null, progress: undefined });
  try {
    // Apex is too slow on a processor; it needs graphics support with 16-bit maths.
    const gpu = (navigator as any).gpu;
    if (weights.device === "webgpu" && !(await gpu?.requestAdapter())?.features.has("shader-f16"))
      throw new Error("this browser has no suitable graphics support. Choose the fast model instead.");
    if (current !== session) return false;
    const result = await ask({ type: "load", weights }, (loaded) => {
      if (current === session)
        update({ progress: Math.min(loaded / 1e6 / weights.megabytes, 1), message: `Fetching the speech model: ${(loaded / 1e6).toFixed(0)} of about ${weights.megabytes} MB` });
    });
    if (current !== session) return false;
    update({
      phase: "ready",
      message: ready,
      model_load_seconds: result.type === "loaded" ? result.seconds : null,
    });
    return true;
  } catch (cause) {
    if (current === session) {
      stopWorker();
      update({ phase: "error", message: `The speech model could not load: ${(cause as Error).message}` });
    }
    return false;
  }
}

async function recognize(audio: ArrayBuffer, stoppedAt = performance.now()) {
  const current = ++session;
  update({ ...cleared, phase: "transcribing", message: "Whisper is running on your own device." });
  try {
    // Decoding in a 16 kHz context resamples to the rate Whisper expects.
    const decoded = await new OfflineAudioContext(1, 1, 16000).decodeAudioData(audio);
    const samples = new Float32Array(decoded.length);
    for (let channel = 0; channel < decoded.numberOfChannels; channel++)
      decoded.getChannelData(channel).forEach((value, i) => (samples[i] += value / decoded.numberOfChannels));
    if (current !== session) return;
    const result = await ask({ type: "transcribe", samples: trimSilence(samples) });
    if (current !== session || result.type !== "result") return;
    update({
      phase: "ready",
      message: result.text ? "Done. Review your words below." : "No speech was recognized. Check your microphone and try again.",
      // "Original" keeps the model's own spelling.
      text: settings.language === "en" ? result.text : everydaySpelling(result.text),
      raw_text: result.text,
      seconds: decoded.duration,
      inference_seconds: result.seconds,
      latency_seconds: (performance.now() - stoppedAt) / 1000,
    });
  } catch (cause) {
    if (current === session) update({ phase: "ready", message: `Transcription failed: ${(cause as Error).message}` });
  }
}

// Streams the microphone's spectrum to the ring until the returned function is called.
function meter(stream: MediaStream) {
  const context = new AudioContext();
  const analyser = context.createAnalyser();
  analyser.fftSize = 256;
  context.createMediaStreamSource(stream).connect(analyser);
  const spectrum = new Uint8Array(analyser.frequencyBinCount);
  let frame = requestAnimationFrame(function draw() {
    analyser.getByteFrequencyData(spectrum);
    // Speech sits in the lower bins; the rest is nearly always empty.
    const levels = Array.from(spectrum.subarray(1, 38), (value) => value / 255);
    listeners.levels.forEach((listener) => listener({ payload: levels }));
    frame = requestAnimationFrame(draw);
  });
  return () => {
    cancelAnimationFrame(frame);
    void context.close();
  };
}

async function record() {
  const current = ++session;
  const stream = await navigator.mediaDevices.getUserMedia({
    // Call-style clean-up can swallow the first word, which hurts recognition.
    audio: { noiseSuppression: false, echoCancellation: false, autoGainControl: true },
  });
  let stopMeter = () => {};
  const release = () => {
    stopMeter();
    stream.getTracks().forEach((track) => track.stop());
  };
  if (current !== session) return release();
  stopMeter = meter(stream);
  const recorder = new MediaRecorder(stream);
  const parts: Blob[] = [];
  const started = performance.now();
  const timer = setInterval(() => {
    const seconds = (performance.now() - started) / 1000;
    if (seconds >= LIMIT_SECONDS) recording?.stop();
    else update({ seconds });
  }, 100);
  const finish = (keep: boolean) => {
    clearInterval(timer);
    recording = undefined;
    const stoppedAt = performance.now();
    recorder.onstop = () => {
      release();
      if (keep) void new Blob(parts).arrayBuffer().then((audio) => recognize(audio, stoppedAt));
    };
    if (recorder.state === "inactive") recorder.onstop(new Event("stop"));
    else recorder.stop();
  };
  recording = { stop: () => finish(true), discard: () => finish(false) };
  recorder.ondataavailable = (event) => parts.push(event.data);
  // A disconnected microphone discards the recording, as on the desktop.
  stream.getAudioTracks()[0].onended = () => {
    if (!recording) return;
    recording.discard();
    update({ ...cleared, phase: "ready", message: "The microphone disconnected, so the recording was discarded." });
  };
  recorder.start();
  update({ ...cleared, phase: "recording", message: `Using ${stream.getAudioTracks()[0].label || "your microphone"}` });
}

const commands: Record<string, (args: any) => unknown> = {
  snapshot: () => ({ view, settings }),
  // The browser itself chooses the input, so the demo has no picker.
  microphones: () => [],
  recording: async ({ active }) => {
    if (!active) return recording?.stop();
    if (!navigator.mediaDevices) throw "This browser does not offer microphone access here.";
    try {
      await record();
    } catch (cause) {
      throw (cause as Error).name === "NotAllowedError"
        ? "Microphone access was blocked. Allow it in your browser, or play the sample clip instead."
        : `The microphone could not start: ${(cause as Error).message}`;
    }
  },
  sample: async () => {
    if (view.phase !== "ready" && !(await load())) return;
    const response = await fetch(new URL("jfk.flac", document.baseURI));
    if (!response.ok) throw "The sample clip could not be loaded.";
    await recognize(await response.arrayBuffer());
  },
  cancel: async () => {
    const wasTranscribing = view.phase === "transcribing";
    session++;
    recording?.discard();
    update({ ...cleared, phase: "ready", message: "Cancelled. Nothing was kept." });
    // Inference cannot be interrupted, so its worker is replaced (weights are cached).
    if (wasTranscribing) await load("Cancelled. Restarting the speech engine…");
  },
  reload: () => load(),
  save_settings: async ({ settings: next }) => {
    const modelChanged = weightsFor(next.model, next.language) !== weightsFor(settings.model, settings.language);
    settings = next;
    if (!modelChanged) return;
    if (worker) await load();
    else update({ message: needsModel() });
  },
  copy_text: () => navigator.clipboard.writeText(view.text),
};

export const isTauri = () => true;
export const invoke = async (command: string, args: unknown = {}) => commands[command](args);
export const listen = async <T>(name: string, listener: (event: { payload: T }) => void) => {
  listeners[name].add(listener);
  return () => void listeners[name].delete(listener);
};
