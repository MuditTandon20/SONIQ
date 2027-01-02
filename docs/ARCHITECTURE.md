# Architecture

`python -m soniq` calls `cli.main`. Small modules own current responsibilities:

- `audio.py`: enumerate microphone inputs, capture native-rate mono int16 WAV, decode files to float32 mono 16 kHz.
- `asr.py`: initialize one CPU Whisper model, transcribe multiple files, consume lazy segments before stopping the inference timer.
- `evaluation.py`: validate JSONL, normalize reference/hypothesis pairs, calculate corpus metrics and latency summaries.
- `experiments.py`: independent fixed-size chunk comparisons with peak process memory.
- `text.py`: opt-in whitespace/filler/paragraph cleanup; verbatim by default.
- `worker.py`: the desktop's NDJSON speech worker (see below).
- `cli.py`: arguments, explicit recording confirmation, results, non-overwriting reports and final error reporting.

Capture uses blocking 50 ms reads directly into a temporary WAV. It never accumulates the recording in RAM. PortAudio resources close on success, cancellation and failure. A same-directory hard link publishes the finished WAV without overwriting another file; NTFS supports this, other filesystems may return an actionable OS error. The temporary name is removed afterward. No asynchronous infrastructure is needed for timed capture. Recording does not perform recognition concurrently.

PyAV, already required by faster-whisper, handles downmixing/resampling of everything except mono 16-bit WAV. File transcription decodes the entire clip in memory: use short dictation clips, not multi-hour media. It does not implement streaming or backpressure. Model startup is measured separately from decoding and inference. Inference includes feature extraction, decoding and segment iteration; reported RTF excludes model load and file decoding.

The CLI works without the desktop app. There is no database or network service.

## Desktop data path

React/TypeScript renders preferences and transcript/status inside Tauri's system WebView2. Rust owns shortcuts, CPAL capture, native insertion, clipboard, settings and worker supervision. Python owns faster-whisper, optional Silero VAD and conservative text cleanup. One worker exchanges newline-delimited JSON over stdin/stdout; stderr carries diagnostics. A Windows kill-on-close job prevents orphaned worker processes after a crash.

Window configuration disables automatic creation. Setup registers the complete runtime before creating the main and indicator WebViews, so their first IPC snapshot can read preferences. While the bar is enabled, closing the main window only hides it; **Quit SONIQ** exits, which removes the key hook and stops the worker. With the bar disabled, closing the main window exits. `hotkey.rs` owns the Caps Lock hook on its own thread and reports press, release and tap on another, so a slow handler never delays the keyboard. `bar.rs` places the bar without activating it.

1. A button or key press begins an explicit session. With automatic insertion enabled, a recording started by the key or the bar looks up the focused field beside the microphone, reading its metadata and never its text.
2. Each explicit start resolves the saved microphone preference against current inputs, falling back to the current Windows default without overwriting that preference. The opened input name appears in status; disconnection during capture fails rather than switching sources mid-recording. A dedicated CPAL thread downmixes native-rate audio to mono int16 in a preallocated buffer capped at 120 seconds. The bar shows the measured level. Inference and disk writes happen outside the audio callback.
3. Stop/release closes capture and writes a temporary WAV. Python reads it with the standard `wave` module, resamples it to mono float32 16 kHz with NumPy ([why](DECISIONS.md#no-ffmpeg-in-the-package)), reuses the loaded model and returns original/cleaned text plus timing.
4. Rust checks worker generation and session ID, discarding late results. It records the instant capture stops and, when the transcript arrives, reports the elapsed stop-to-transcript time (`latency_seconds`) beside the worker's own `inference_seconds`; a new session or cancellation clears both. The UI derives real-time speed and word count from these values and the recorded duration. Insertion verifies window, process, field identity, password/read-only/enabled state, modifiers and the session, then pastes through a borrowed clipboard and restores it. When the clipboard cannot be restored, and always in terminals, it types instead and repeats the checks before each character: synchronous `WM_CHAR` for verified Unicode `RichEditD2DPT` windows, paced Unicode `SendInput` elsewhere. Typing can leave partial text. Windows cannot make the focus check and delivery atomic ([details](DECISIONS.md#pasting-instead-of-typing)).
5. Normal completion/cancellation drops session files. In-flight ASR cancellation kills/reloads the worker. A named mutex prevents multiple instances; startup removes app-owned stale capture directories.

Live preview is optional: at most once every four seconds, a snapshot of the last twelve seconds goes to the same worker with beam 1. One request can be in flight. Final ASR uses the full clip with beam 5. A preview can delay final processing; partials remain provisional. This is rolling re-transcription, not cumulative stabilization, incremental decoding or automatic endpointing.

Desktop settings use validated JSON and atomic replacement. Audio briefly resides in app-local captures; deletion is not secure erasure. No transcript history, text-content scraping, local LLM, training pipeline or cloud inference exists. PyInstaller bundles the worker/runtime as a folder resource; Tauri creates a per-user NSIS installer. Model preparation remains explicit.

Preferences edits stay in a React draft until the native save succeeds. The Dictation session panel uses saved settings. Hindi and Hinglish select the Hindi decoder with separate fixed script prompts; English and automatic detection use no script prompt. These settings guide recognition rather than rewriting its output.

The source/frozen worker reads bounded binary NDJSON frames. A frame over 64 KiB is fully drained before parsing the next one. Download permission requires `--download` at process start plus a boolean load-request flag. The worker loads only names listed in `soniq/models.py`. `models.resolve` fetches or finds that model's pinned commit, then requires exactly the pinned files with matching SHA-256 hashes before `WhisperModel` is constructed. A model entry can fix its decode language: the `hinglish-*` models set `en`, so `Transcriber.decode_options` ignores the requested language mode and its Devanagari script hint. The native launcher removes inherited Python path variables and disables Hugging Face telemetry and implicit token use for the worker. Debug builds use the checkout's worker; release builds require the bundled executable. Capture threads retain a shared temporary-directory handle until all WAV writes finish. Cancelling a recognition pass holds its directory until the old worker stops, then reloads the model before another session can start. Cancelling during native insertion only invalidates the session; no recognition is pending, so the worker keeps its model. Transcription fields are validated before decoding. Preview WAVs are written outside the shared runtime lock.
