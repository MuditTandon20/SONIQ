# SONIQ

Private voice dictation for Windows. Hold **Caps Lock** in any app, speak, and the text appears at your cursor. Speech is recognized on your own computer, in English, Hindi and Hinglish, and audio is never uploaded.

**[Try the live browser demo](https://mudittandon20.github.io/SONIQ/)**: Whisper running inside your browser tab.

## Features

- **Push to talk in any app.** The text is pasted into the field where you started. SONIQ never presses Enter.
- **Offline recognition.** Models are downloaded once, on request, and verified against pinned SHA-256 hashes.
- **Hindi and Hinglish in English letters**, for example "kal meeting hai".
- **Floating bar** with the measured microphone level. It never takes the keyboard focus.
- **Careful insertion.** Password, read-only and administrator windows are refused, and your clipboard is put back.
- **No history.** No account, telemetry or stored transcripts.
- **Python CLI** for recording, transcription and accuracy benchmarks.

## How it works

| Part | Technology | Responsibility |
| --- | --- | --- |
| Interface | React, TypeScript | Dictation view, preferences and floating bar |
| Desktop shell | Rust, Tauri 2 | Microphone, talk key, text insertion, settings, worker supervision |
| Speech engine | Python, faster-whisper | Recognition, silence filter, spelling and cleanup |
| Browser demo | Transformers.js, ONNX Runtime Web | The same interface with in-browser recognition |

The shell and the engine exchange newline-delimited JSON over stdin/stdout. See [ARCHITECTURE](docs/ARCHITECTURE.md) for the data path and [DECISIONS](docs/DECISIONS.md) for the reasoning.

## Getting started

Requirements: 64-bit Windows (tested on Windows 11), Python 3.12, Node.js 22.12+, stable Rust with the MSVC target, Visual Studio C++ Build Tools and WebView2. No prebuilt installer is published.

```powershell
git clone https://github.com/MuditTandon20/SONIQ.git
Set-Location .\SONIQ
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --require-hashes -r requirements.lock
.\.venv\Scripts\python.exe -m pip install --no-deps --no-build-isolation -e .
npm ci
npm run desktop
```

1. On first start, select **Download selected model**.
2. Click into a text box, hold **Caps Lock**, speak and release. A short tap still toggles capitals.
3. If the text cannot be inserted, click the bar to copy it instead.

A recording is limited to 120 seconds. Closing the main window leaves the bar and the talk key active; **Quit SONIQ** stops everything.

### Models

| Model | Languages | Download | Notes |
| --- | --- | ---: | --- |
| `hinglish-swift` (default) | English, Hindi, Hinglish | 81 MB | Fast |
| `hinglish-apex` | English, Hindi, Hinglish | 819 MB | More accurate, several seconds per sentence |
| `hinglish-prime` | English, Hindi, Hinglish | 3.1 GB | Needs about 3.5 GB of free memory |
| `tiny`, `base`, `small` | English and other languages | 75 / 142 / 464 MB | General Whisper |

### Build an installer

Close SONIQ first, then run:

```powershell
npm run package
```

This freezes the speech engine with PyInstaller and writes an unsigned, per-user NSIS installer to `src-tauri\target\release\bundle\nsis`. Windows may warn about an unknown publisher.

## Command line

```powershell
.\.venv\Scripts\python.exe -m soniq devices
.\.venv\Scripts\python.exe -m soniq record recordings\sample.wav --seconds 8
.\.venv\Scripts\python.exe -m soniq transcribe recordings\sample.wav --model base --language en --download
```

`--download` is needed only the first time. Recording starts after you press Enter, and Ctrl+C discards it. Existing files are never overwritten.

To measure accuracy, list your clips in a JSONL file, with audio paths relative to that file:

```json
{"audio": "../recordings/sample.wav", "reference": "The words actually spoken."}
```

```powershell
.\.venv\Scripts\python.exe -m soniq evaluate reports\evaluation.jsonl --model tiny base --language en --report reports\comparison.json
.\.venv\Scripts\python.exe -m soniq experiment reports\evaluation.jsonl --model tiny --chunks 4 8 12 --language en
```

`evaluate` reports word and character error rates, latency and real-time factor. `experiment` compares chunk sizes. Reports contain transcripts unless you pass `--summary-only` to `evaluate`.

## Accuracy

Word error rate of the Windows app models on 30 sentences (10 per language) by one speaker, CPU only, INT8:

| Model | English | Hindi | Hinglish | Median time per sentence |
| --- | ---: | ---: | ---: | ---: |
| `hinglish-swift` | 3.7% | 17.0% | 28.6% | 0.8 s |
| `hinglish-apex` | 3.7% | 7.4% | 15.2% | about 7 s |

This is a small sample, and the spelling list was tuned on these clips, so the Hindi and Hinglish figures are optimistic for new speech. [BENCHMARKS](docs/BENCHMARKS.md) has the method, public data sets and limitations.

## Browser demo

`npm run dev:web` serves the demo and `npm run build:web` writes it to `dist-web/`. It reuses the desktop interface and replaces the Tauri bridge with `web/bridge.ts`. Audio stays in the tab; model weights come from Hugging Face after you press a button. The talk key, automatic insertion and cleanup modes exist only in the Windows app.

## Development

```powershell
.\.venv\Scripts\python.exe -m pytest -q
node --test tests/speech.test.mjs
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

The Python tests decode real audio files but mock the microphone and the model. CI runs these checks plus vulnerability audits of the Python, npm and Rust dependencies. A second workflow builds the installer and tests it on a clean runner.

`scripts/check-native-insertion.ps1` tests text insertion in real Edge and Notepad windows. It uses the keyboard focus and the clipboard, so leave the computer alone while it runs:

```powershell
cargo build --locked --manifest-path src-tauri/Cargo.toml --example insertion_probe
powershell -NoProfile -STA -ExecutionPolicy Bypass -File scripts/check-native-insertion.ps1
```

## Privacy and limitations

- Recordings are temporary files, deleted after each dictation. Deletion is not secure erasure.
- Settings are stored in `%APPDATA%\ai.soniq.desktop\settings.json`.
- Windows cannot check the focus and paste in one step, so another app could take the focus in between. For sensitive text, switch off **Type into the app I am using** and copy by hand.
- Recognition makes mistakes, especially with names and numbers. Check the text before you send it.

[SECURITY](docs/SECURITY.md) describes the threat model and the protections.

## License

SONIQ is [MIT licensed](LICENSE). Bundled libraries and speech models keep their own licenses; see [THIRD_PARTY_NOTICES](docs/THIRD_PARTY_NOTICES.md).
