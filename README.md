# SONIQ

Local, Windows-first voice dictation with a Tauri desktop interface and a reusable Python speech engine. Audio recognition stays on your device. The CLI remains available for recording, evaluation and experiments.

**[Try the live browser demo](https://mudittandon20.github.io/SONIQ/)**: real Whisper recognition running inside your browser tab, in English, Hindi or Hinglish. Hindi speech is written in English letters. It is a demo of the interface and recognition, not the Windows app (see [Browser demo](#browser-demo)).

Start with the [Hinglish project walkthrough and 12 interview questions with answers](docs/PROJECT-GUIDE.md), or the English [plain-language explanation and interview guide](docs/INTERVIEW-GUIDE.md). The [speech benchmark](docs/BENCHMARKS.md) covers English, Hindi and mixed Hindi/English. [Security checks](docs/SECURITY.md) cover the desktop, worker and dependencies.

## Results at a glance

Measured on 2026-12-02 on the development laptop (CPU only, INT8, VAD on, `small` model, beam 5) with 20 public clips per language. Full tables, method and caveats are in [BENCHMARKS](docs/BENCHMARKS.md).

| Measure | English | Hindi | Hinglish |
| --- | ---: | ---: | ---: |
| Word error rate (WER) | 6.59% | 57.31% | 78.82% |
| Character error rate (CER) | 2.81% | 25.07% | 58.42% |
| Speed (real-time factor, lower is faster) | 0.33 | 1.06 | 2.72 |

| Engineering measure | Value |
| --- | --- |
| Worker cold start to ready (`small`, cached) | 1.6 s |
| English clip, request to transcript through the real worker (median, `small` / `base`) | 1.81 s / 0.65 s |
| Worker overhead beyond model inference | about 20 ms per request |
| Peak RAM (`tiny` / `base` / `small`, English) | 268 / 334 / 708 MiB |
| Model weights on disk (`tiny` / `base` / `small`) | 75 / 142 / 464 MB |
| Release executable / installer (2026-12-02 build, unsigned) | 8.4 MiB / 73.7 MiB |
| One real dictation in the app (English, `base`, 5.2 s of speech) | text ready 1.0 s after stop, 6.0× real time |
| Automated tests | 77 Python, 10 Rust, 3 JavaScript |

English is usable; Hindi and Hinglish remain experimental. Timings vary up to about 4× between runs on this laptop (see [CHALLENGES C18](docs/CHALLENGES.md)), so treat them as one sample. After each dictation the app shows its own measured audio length, time from stop to transcript, recognition time, real-time speed and word count.

Source repository: [MuditTandon20/SONIQ](https://github.com/MuditTandon20/SONIQ).

Application code is MIT licensed; dependencies, evaluation audio and model weights retain their own licenses.

The desktop interface uses a mulberry and coral theme: a full-width voice stage with a reactive ring around the microphone, and the transcript below it. Vermilion is reserved for an open microphone and errors. Recording and processing animations follow the actual engine state; reduced-motion preferences disable animations. The redesigned UI does not change the speech engine or microphone activation controls.

## Desktop (Windows PowerShell)

After the Python setup below, install the desktop dependencies and run:

```powershell
npm ci
npm run desktop
```

Development requires Node 22.12+, Rust stable with the MSVC target, Visual Studio C++ Build Tools and Windows WebView2. The installed application bundles Python and its inference libraries; development uses `.venv\Scripts\python.exe`.

1. Wait for the local engine to become ready. If weights are missing, select **Download selected model**; downloading is explicit.
   Check **Preferences → Microphone** and explicitly select the input you intend to speak into. **Windows default input** may still be the laptop microphone even when a headset is connected.
2. Click into any text box, for example in WhatsApp, ChatGPT or Claude. Hold **Caps Lock**, speak, and release it. SONIQ writes the text there and never presses Enter. A short tap on Caps Lock still toggles capitals. Preferences can change the key or the microphone. If a microphone disconnects during capture, the recording fails and is discarded; the next recording checks devices again.
3. A short see-through line stays at the bottom of the screen and grows into a bar while SONIQ listens and writes. Click it to start and stop without holding the key. It never takes the keyboard focus. Each recording is capped at 120 seconds; cancel with the bar's cross, or Escape while the main window is focused. Closing the main window keeps the bar and the key working; **Quit SONIQ** stops everything.
4. In the main window, switch to **Original** to recover the ASR result. **Copy** writes the selected transcript to the Windows clipboard.
5. Before writing, SONIQ checks that the window, process and text box are the ones where you started. It never restores focus or reads the text box. If something changed, the bar offers the text to copy instead.

SONIQ writes by pasting: it borrows the clipboard for about a second and puts back what you had copied. If that is impossible, for example with copied files, it types instead, which is slower. Password, read-only and administrator windows are refused. Windows offers no atomic focus-check-and-paste operation, so another app could take the focus in the brief moment between. For sensitive text, switch off **Type into the app I am using** and copy by hand. See [D23](docs/DECISIONS.md).

Preferences offer one setting for English, Hindi and Hinglish together, written in English letters (Swift, 81 MB, fast; Apex, 819 MB, more accurate but slow; Prime, 3.1 GB; see [D22](docs/DECISIONS.md)), English only or other languages with tiny/base/small, int8/float32 CPU execution, terminology hints, optional Silero silence filtering, and opt-in cleanup. Verbatim is the default. Cleanup only adjusts whitespace, optional “um”/“uh” removal, and sentence paragraph breaks; digit-bearing and recognizable technical text stays verbatim. Names and facts still require review. No LLM is enabled without a fixed-set quality comparison demonstrating a useful improvement.

Experimental live preview refreshes a rolling 12-second window at most once every four seconds, with one request in flight. It is provisional, may repeat/change text, and is never inserted. Final ASR uses the complete bounded recording. This is windowed re-transcription, not an incremental Whisper decoder. Silence filtering does not automatically stop recording; the user controls boundaries.

Settings are validated and atomically replaced under `%APPDATA%\ai.soniq.desktop\settings.json`. Temporary desktop captures live under `%LOCALAPPDATA%\ai.soniq.desktop\captures`; normal completion/cancellation removes them, and startup removes leftover app-owned session directories after crashes. Deletion is not secure erasure. A named Windows mutex prevents multiple app instances. Quitting the app terminates its supervised worker. No autostart or background microphone activation is configured.

## Browser demo

`npm run dev:web` serves the demo and `npm run build:web` writes it to `dist-web/`. It is the same React interface with the Tauri bridge replaced by `web/bridge.ts`, and it runs Whisper models (ONNX, pinned commits in `web/models.ts`) in a Web Worker. English uses Whisper `base` or `small`. Hindi and Hinglish use Oriserve models that write English letters: Swift (106 MB, CPU) for "Fast" and Apex (606 MB, WebGPU) for "Accurate". Measured error rates are in [BENCHMARKS](docs/BENCHMARKS.md). Audio stays in the tab. The page downloads model weights from Hugging Face only after you press a button.

It does not use the Python engine, so the benchmark figures above do not describe it. It has no global shortcut, automatic typing, voice filtering, clean-up modes or language detection.

## Build an installer

Automated desktop checks on 2026-11-25 exercised the actual insertion code with dedicated Edge and Notepad fixtures, including Hindi characters, accented text, emoji, 133- and 780-character text, focus changes, password/read-only refusal and cancellation of native insertion. These checks used fixed test strings and no microphone. Modern Notepad required synchronous delivery to its verified Unicode editor window; other fields receive paced Unicode input. Each character rechecks focus, modifiers and the active session. Interrupted insertion can leave text already delivered in the target; cancellation does not undo it. Review the field before copying again.

Close the running SONIQ desktop app before packaging, and wait for packaging to finish before launching the release executable.

```powershell
.\.venv\Scripts\python.exe -m pip install --require-hashes -r requirements.lock
.\.venv\Scripts\python.exe -m pip install --no-deps --no-build-isolation -e .
npm run package
```

This packages the speech worker with PyInstaller and creates a per-user NSIS installer under `src-tauri\target\release\bundle\nsis`. Model weights are downloaded separately; they are not embedded or committed. WebView2 installation may require a download if the Windows runtime is missing. Local builds are unsigned, so Windows may show an unknown-publisher warning. Published installers are on the [releases page](https://github.com/MuditTandon20/SONIQ/releases); they are unsigned too.

The installed resource directory includes `LICENSE` and `THIRD_PARTY_NOTICES.md` alongside the bundled worker. The folder `licenses` holds the licence texts of the bundled libraries, and the installer shows its terms first. The developer collected them; no lawyer has reviewed them.

The current unsigned installer has passed isolated-directory install/uninstall and native startup, single-instance and idle worker shutdown/crash checks on the development machine. Physical start/stop and indicator visibility were checked with the owner. Recognition still needs review; the limited headset and vocabulary comparisons are recorded in [CHALLENGES](docs/CHALLENGES.md). Clean-machine validation and target-app acceptance remain separate gates.

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
```

The Windows GitHub Actions workflow runs Python, frontend and Rust checks; configuring a workflow is separate from observing it pass remotely.

The verified source passed [remote Windows checks, including strict Clippy](https://github.com/MuditTandon20/SONIQ/actions/runs/45586073415). The separate [Windows installer smoke workflow passed](https://github.com/MuditTandon20/SONIQ/actions/runs/45583459268): it builds and installs on a fresh hosted runner, checks the frozen worker with external Python removed from its PATH and an empty offline model cache, then uninstalls. Hosted-runner checks do not establish clean consumer-machine, microphone or speech-quality acceptance. No binary is automatically published.

To repeat insertion acceptance, leave the dedicated test windows untouched while the check runs:

```powershell
cargo build --locked --manifest-path src-tauri/Cargo.toml --example insertion_probe
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-native-insertion.ps1
```

The helper invokes the production native field code and accepts only fixed fixture cases. It opens isolated Edge and Notepad fixtures under ignored `artifacts/`, never opens the microphone, and never reads existing documents or clipboard contents. It does use the clipboard and the keyboard focus, so do not use the computer meanwhile. Text on the clipboard is put back without formatting; the check stops at the start if the clipboard holds anything else.

## Setup (Windows PowerShell)

```powershell
Set-Location .\SONIQ
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --require-hashes -r requirements.lock
.\.venv\Scripts\python.exe -m pip install --no-deps --no-build-isolation -e .
.\.venv\Scripts\python.exe -m pytest -q
```

`requirements.lock` holds the exact tested packages with their PyPI SHA-256 hashes, so pip refuses any substituted file. Its header explains how to regenerate it after testing new versions. Use Python 3.12 for the tested setup (minimum 3.11 for the patched model-cache lock library). Activation is unnecessary. The faster-whisper dependency uses native CTranslate2 and PyAV wheels. If Windows reports a missing runtime DLL, install Microsoft's supported Visual C++ x64 Redistributable. The CPU setup includes its audio decoder.

## Record and transcribe

```powershell
.\.venv\Scripts\python.exe -m soniq devices
.\.venv\Scripts\python.exe -m soniq record recordings\sample.wav --seconds 8
# Choose an input device by the index printed above, if needed:
.\.venv\Scripts\python.exe -m soniq record recordings\other.wav --seconds 8 --device 1
.\.venv\Scripts\python.exe -m soniq transcribe recordings\sample.wav --model base --language en --download
# Later runs use cached model files and default to offline loading:
.\.venv\Scripts\python.exe -m soniq transcribe recordings\sample.wav --model base --language en
```

Recording waits for Enter, displays RECORDING, then stops after the requested duration (maximum 600 seconds). Ctrl+C discards partial capture. Existing output files are never overwritten. Windows must allow microphone access for desktop apps. Device indexes can change when hardware changes. A disconnected or busy microphone returns an error; input overflow discards the recording rather than silently accepting missing samples.

`--download` lets the faster-whisper downloader fetch one of the pinned models in `soniq/models.py`, such as [Systran/faster-whisper-base](https://huggingface.co/Systran/faster-whisper-base), at a fixed commit. Every file is checked against its pinned SHA-256 before each load; a changed or extra file is refused. Other model names are refused. It never uploads your audio. Downloads can be large; remove the flag once cached. For research, a local converted model directory that you name explicitly also works as `--model`; the desktop app never loads one. Use multilingual `tiny`, `base`, or `small` for Hindi, or `hinglish-prime` for Roman-script Hinglish (it always decodes as English and ignores `--language`); omit `--language` for detection or use `hi`. A preliminary licensed 20-clip Hindi test had high word error rates, including about 57.5% with small and VAD through the packaged worker. Hindi/Hinglish should be treated as experimental; reliable everyday quality has not been established. See CHALLENGES for the pinned subset and limitations. Review each model's license before redistribution.

Transcription accepts multiple files and loads the model once per command. The default is multilingual base, CPU, int8, beam size 5. Use `--compute-type float32` or `--beam-size 1` for measured comparisons. WAV, FLAC and other formats supported by PyAV are decoded to mono 16 kHz. Exact digital silence returns an empty transcript; ambient noise can still produce hallucinations. Silero VAD runs only with `--vad`; the CLI applies no text cleanup.

## Evaluate real recordings

Create a UTF-8 JSONL file containing one object per line. Paths are relative to the manifest. References must be independently checked against the audio, never copied from ASR output. Use consented or licensed audio.

```powershell
New-Item -ItemType Directory -Force reports | Out-Null
'{"audio":"../recordings/sample.wav","reference":"The words actually spoken in your recording."}' | Set-Content -Encoding UTF8 reports\evaluation.jsonl
.\.venv\Scripts\python.exe -m soniq evaluate reports\evaluation.jsonl --model tiny base --language en --download --report reports\comparison.json
.\.venv\Scripts\python.exe -m soniq evaluate reports\evaluation.jsonl --model base --compute-type float32 --language en --repeats 3
```

Replace the example reference with your real transcript. Reports contain corpus WER/CER, model startup, audio decoding and inference times, aggregate real-time factor, median latency, configuration and dependency versions. p95 is reported only for at least 20 observations. Repetitions reuse the model but include the first inference; there is no hidden warmup. One clip cannot establish general accuracy. Compare identical recordings, references, language and decoding settings. Normalization applies NFC, case folding, punctuation-to-spaces and whitespace collapse; Hindi vowel marks remain intact. Spaces count in CER. Empty references permit silence/hallucination tests; jiwer counts insertions for these cases.

JSON is printed to the terminal. Evaluation with `--summary-only` omits sample paths, references and hypotheses, including when saving a report. Otherwise transcripts are persisted only if you explicitly redirect output or request `--report`; report paths must not exist already. Shell history and terminal scrollback can still retain text. Recordings remain at the output paths you select. Since 2026-12-08 the development copy lives at `D:\Projects\SONIQ`, outside OneDrive. Folders you choose elsewhere (for example under a synced Desktop or Documents) may still be synced by your OS account independently of this application. Choose a non-synced location for sensitive recordings, reports, or model caches. The application has no telemetry, clipboard monitoring, web server, or transcript history.

## Verification and boundaries

See [CHALLENGES](docs/CHALLENGES.md) for actual verification results and limitations, [DECISIONS](docs/DECISIONS.md) for dependencies, [ARCHITECTURE](docs/ARCHITECTURE.md) for execution paths, and [LEARNING](docs/LEARNING.md) for concepts. Tests create real audio files but mock microphone capture and model lifecycle where hardware independence is needed. Those tests do not prove a physical microphone works. GPU execution, Hindi/Hinglish accuracy, CPU utilization and interactive capture latency remain unverified unless explicitly recorded there. Do not infer release readiness from unit tests or one familiar English sample.

## Chunk-size experiments

```powershell
.\.venv\Scripts\python.exe -m soniq experiment reports\evaluation.jsonl --model tiny --chunks 4 8 12 --language en --report reports\chunks.json
.\.venv\Scripts\python.exe -m soniq experiment reports\evaluation.jsonl --model tiny --chunks 4 8 12 --language en --vad --report reports\chunks-vad.json
```

Models must already be cached. Independent non-overlapping chunks report corpus WER/CER, per-chunk latency, RTF and Windows peak process memory. Punctuation/boundary differences may be hidden by normalized WER. This experiment does not measure live microphone-to-preview latency or stabilized streaming. Use a held-out, consented multilingual corpus before quality conclusions or fine-tuning.
