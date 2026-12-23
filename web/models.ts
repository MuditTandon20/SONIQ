// Weights for the browser demo, fetched at fixed commits like the desktop app's
// pinned models. General Whisper writes Hindi speech in Urdu script or translates
// it, so Hindi and Hinglish use models trained to write it in English letters.
export type Weights = {
  repo: string;
  revision: string;
  megabytes: number;
  device: "wasm" | "webgpu";
  dtype: "q8" | "q4f16";
  // Whisper language token to decode with; the Hinglish models expect English.
  decode: string;
};

const base: Weights = {
  repo: "onnx-community/whisper-base", revision: "27a07b4b52b3a4c5886134bb4320e93e1a4bbc7c",
  megabytes: 80, device: "wasm", dtype: "q8", decode: "en",
};
const small: Weights = {
  repo: "onnx-community/whisper-small", revision: "36050c46d777d46dc4b5f43f6d90574fc38f8732",
  megabytes: 252, device: "wasm", dtype: "q8", decode: "en",
};
const swift: Weights = {
  repo: "Hirecentive-D3l/Whisper-Hindi2Hinglish-Swift-ONNX", revision: "5f3742e111fdb0ee9f6d5356e325a47bd7783b98",
  megabytes: 106, device: "wasm", dtype: "q8", decode: "en",
};
const apex: Weights = {
  repo: "onnx-community/Whisper-Hindi2Hinglish-Apex-ONNX", revision: "805e4515dcbd6a289b64b73c6b5e69130610f8ab",
  megabytes: 606, device: "webgpu", dtype: "q4f16", decode: "en",
};

export function weightsFor(quality: string, language: string): Weights {
  if (language === "en") return quality === "accurate" ? small : base;
  return quality === "accurate" ? apex : swift;
}
