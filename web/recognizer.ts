// Runs Whisper inside the visitor's browser. Audio only ever arrives by
// postMessage from this same page; the network is used for model weights only.
import { env, pipeline } from "@huggingface/transformers";
import type { AutomaticSpeechRecognitionPipeline } from "@huggingface/transformers";
import wasmUrl from "onnxruntime-web/ort-wasm-simd-threaded.wasm?url";

// Weights are fetched at fixed commits, like the desktop app's pinned models.
const revisions: Record<string, string> = {
  tiny: "ff4177021cc41f7db950912b73ea4fdf7d01d8e7",
  base: "27a07b4b52b3a4c5886134bb4320e93e1a4bbc7c",
};

export type Request =
  | { type: "load"; model: string }
  | { type: "transcribe"; samples: Float32Array; language: string };
export type Reply =
  | { type: "progress"; loaded: number }
  | { type: "loaded"; seconds: number }
  | { type: "result"; text: string; seconds: number }
  | { type: "error"; message: string };

const reply = (message: Reply) => self.postMessage(message);
env.allowLocalModels = false;
env.backends.onnx.wasm!.wasmPaths = { wasm: new URL(wasmUrl, self.location.href).href };

let recognizer: AutomaticSpeechRecognitionPipeline | undefined;

async function load(model: string) {
  const started = performance.now();
  const received = new Map<string, number>();
  recognizer = await pipeline("automatic-speech-recognition", `onnx-community/whisper-${model}`, {
    revision: revisions[model],
    device: "wasm",
    dtype: "q8",
    progress_callback: (event) => {
      if (event.status !== "progress") return;
      received.set(event.file, event.loaded);
      reply({ type: "progress", loaded: [...received.values()].reduce((a, b) => a + b, 0) });
    },
  });
  reply({ type: "loaded", seconds: (performance.now() - started) / 1000 });
}

async function transcribe(samples: Float32Array, language: string) {
  if (!recognizer) throw new Error("The speech model is not loaded.");
  const started = performance.now();
  // Exact digital silence is deterministic, as in soniq/asr.py.
  let text = "";
  if (samples.some((value) => value !== 0)) {
    const result = await recognizer(samples, {
      language,
      task: "transcribe",
      // Whisper hears 30 seconds at a time; longer recordings are overlapped.
      ...(samples.length > 30 * 16000 ? { chunk_length_s: 30, stride_length_s: 5 } : {}),
    });
    text = (Array.isArray(result) ? result[0] : result).text.trim();
  }
  reply({ type: "result", text, seconds: (performance.now() - started) / 1000 });
}

self.onmessage = ({ data }: MessageEvent<Request>) => {
  const work = data.type === "load" ? load(data.model) : transcribe(data.samples, data.language);
  work.catch((cause) => reply({ type: "error", message: String(cause?.message ?? cause) }));
};
