import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const file = (path: string) => fileURLToPath(new URL(path, import.meta.url));
const site = "https://mudittandon20.github.io/SONIQ/";
// The page itself may only load its own files. The recognizer worker, which is
// governed separately, is the only part that contacts Hugging Face.
const policy = "default-src 'none'; script-src 'self'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'";
const about = "Private voice dictation that runs Whisper on your own device. Try the live browser demo.";

// Browser demo: the desktop interface with the Tauri bridge swapped for web/bridge.ts.
export default defineConfig({
  mode: "web",
  base: "./",
  publicDir: "web/public",
  plugins: [
    react(),
    {
      name: "demo-head",
      transformIndexHtml: (html) =>
        html.replace("<title>SONIQ</title>", `<meta http-equiv="Content-Security-Policy" content="${policy}"/><meta name="referrer" content="no-referrer"/>
<title>SONIQ · on-device voice dictation</title>
<meta name="description" content="${about}"/><meta property="og:title" content="SONIQ"/>
<meta property="og:description" content="${about}"/><meta property="og:url" content="${site}"/>
<meta property="og:image" content="${site}preview.png"/><meta name="twitter:card" content="summary_large_image"/>
<link rel="icon" href="./icon.png"/>`),
    },
  ],
  resolve: {
    alias: [
      { find: /^@tauri-apps\/api\/(core|event)$/, replacement: file("./web/bridge.ts") },
      // The CPU-only runtime is half the size of the WebGPU build the library imports.
      { find: "onnxruntime-web/webgpu", replacement: "onnxruntime-web/wasm" },
    ],
  },
  worker: { format: "es" },
  server: { port: 1430, strictPort: true, host: "127.0.0.1" },
  preview: { port: 1431, strictPort: true, host: "127.0.0.1" },
  build: { target: "es2022", outDir: "dist-web" },
});
