# SONIQ explained simply, plus interview preparation

This guide describes the code as it is on 2026-12-02. Every number here comes from [BENCHMARKS](BENCHMARKS.md) or [CHALLENGES](CHALLENGES.md). If you quote a number in an interview, quote it with its limits.

## 1. What SONIQ is, in one minute

SONIQ is a Windows dictation app. You hold **Caps Lock** in any app, speak, and release. SONIQ turns your speech into text **on your own computer** and writes it into the text box you were using. Nothing is uploaded, and it never presses Enter.

It supports English, Hindi, Hinglish (Hindi and English mixed in one sentence) and automatic language detection. Hindi and Hinglish quality is still experimental, and the docs say so.

There is also a Python command-line tool. It records audio, transcribes files and measures accuracy, so you can compare models with numbers instead of guessing.

**Simple analogy:** think of a small office with three people.
- The **receptionist** (React UI) talks to you and shows results.
- The **manager** (Rust) controls the doors: the microphone, the keyboard shortcut, the clipboard, and typing into other apps. The manager decides what is allowed.
- The **specialist** (Python worker) only listens to audio files and writes down the words. The specialist sits in a separate room and only gets notes passed under the door.

## 2. Tech stack and why each piece is there

| Layer | Technology | Why it was chosen | Cost |
| --- | --- | --- | --- |
| Speech model | faster-whisper (CTranslate2) running OpenAI Whisper weights, CPU, INT8 | Runs offline on an ordinary laptop. No GPU or CUDA setup needed. Multilingual. | Model files are large. Hindi accuracy is limited. |
| Speech engine | Python 3.12 | faster-whisper, NumPy, PyAV and jiwer are Python libraries. The CLI and evaluation code already existed. | A Python runtime has to ship inside the installer. |
| Desktop shell | Tauri v2 (Rust) | Small native app using Windows' built-in WebView2. Rust can call Windows APIs safely. | Rust, Node and MSVC build tools are all needed. |
| Interface | React 19 + TypeScript + plain CSS | Simple component state, type checking, no extra UI library. | Needs a JavaScript build step (Vite). |
| Microphone (desktop) | CPAL (Rust) | Native audio capture without going through Python. | Device and driver behaviour varies. |
| Microphone (CLI) | sounddevice (PortAudio) | Python has no built-in microphone access. | A separate path from the desktop one. |
| Windows integration | `windows` crate | Global shortcut, focused-field checks (UI Automation), clipboard, typing, process jobs. | Unsafe Windows API calls must be handled carefully. |
| Packaging | PyInstaller + Tauri NSIS installer | Users don't need to install Python. | Installer is about 77 MB and unsigned. |
| Quality metrics | jiwer (WER/CER) | Tested edit-distance maths instead of writing my own. | None worth noting. |
| CI | GitHub Actions on Windows | Runs Python, Rust and frontend checks on every push. | A hosted runner is not a real user's PC. |

## 3. Architecture

```
 ┌──────────────── SONIQ desktop process (Rust / Tauri) ───────────────┐
 │                                                                     │
 │  React UI (WebView2)  ──IPC commands──▶  Rust runtime (main.rs)      │
 │        ▲                                   │   one Mutex-guarded     │
 │        └──────── "state" events ◀──────────┘   Runtime struct        │
 │                                            │                         │
 │   capture.rs: CPAL mic → mono i16 buffer (max 120 s) → temp WAV      │
 │   native.rs:  focus checks, clipboard, Unicode typing, single instance│
 │   settings.rs: validated JSON, atomic save                           │
 │   worker.rs:  starts and supervises the Python worker                │
 └───────────────────────────────┬─────────────────────────────────────┘
                                 │ stdin/stdout, one JSON object per line
                                 ▼
          Python speech worker (soniq/worker.py), model kept loaded
          asr.py → faster-whisper → text.py (optional cleanup)
```

Key ideas:

- **Three layers, each doing what it is good at.** React shows things. Rust owns the operating system. Python owns the speech model.
- **One long-lived worker process.** Loading a model takes seconds. The worker loads it once and reuses it for every recording.
- **NDJSON protocol.** Rust writes one JSON line such as `{"command":"transcribe","id":7,"audio":"...wav"}`. Python answers with one line such as `{"event":"transcript","id":7,"text":"..."}`. It is simple to debug and needs no server or network port.
- **A Windows job object** kills the worker automatically if the desktop app crashes, so no orphan process is left using memory.
- **Session IDs and worker generations.** Every recording gets a new number. If an old answer arrives late (after Cancel, say), Rust compares numbers and ignores it.

## 4. What happens when you dictate one sentence

1. **Start.** You click the mic or hold Caps Lock. If automatic insertion is on, Rust first records *which* text field was focused (window, process and UI Automation ID). It never reads the field's text.
2. **Choose the microphone.** Rust lists the inputs again for every recording. If your saved headset is plugged in it is used; otherwise the current Windows default is used. The saved preference is not overwritten, so plugging the headset back in works next time.
3. **Capture.** A CPAL callback mixes the channels to mono 16-bit samples in a pre-allocated buffer. A small always-on-top bar shows that the mic is live and how loud you are. The recording stops at 120 seconds whatever happens.
4. **Optional live preview.** Every 4 seconds, the last 12 seconds are sent for a quick, rough transcription (beam size 1). Only one preview can be in flight at a time. The preview is never typed anywhere.
5. **Stop.** The stream closes and the samples are written to a temporary WAV in a per-session folder.
6. **Recognize.** Python reads the WAV and resamples it to 16 kHz with NumPy, then runs Whisper. For Hindi and Hinglish it passes a short fixed example sentence as a hint about the script. Optional Silero VAD skips silence.
7. **Clean up (optional).** Verbatim is the default. Cleanup only fixes whitespace, can remove "um"/"uh", and can add paragraph breaks. Anything with digits, URLs, code or paths is left untouched. The original text is always kept.
8. **Deliver.** You review the text and press Copy, or (if enabled) Rust re-checks the target field before **every character** it types. If focus changed, a modifier key is held, the field became a password box, or you cancelled, it stops.
9. **Forget.** The temporary audio folder is deleted. There is no transcript history.

## 5. Key features

- Fully local recognition; model downloads only happen after an explicit click or `--download` flag.
- Push-to-talk global shortcut, plus a click-to-record button.
- English, Hindi, Hinglish and auto-detect, with tiny/base/small models and INT8/float32.
- Custom terminology hints (names, jargon) passed to the decoder.
- Safe automatic insertion, refused for password, read-only or disabled fields, or when focus changes.
- Cancel at any point. Late results are discarded, and in-flight recognition restarts the worker.
- Automatic microphone fallback and reconnect.
- Crash cleanup: leftover session folders are deleted at startup, and only one app instance can run.
- A measurement toolkit: corpus WER/CER, latency, real-time factor, chunk-size experiments and peak memory.
- A per-user installer with the Python runtime bundled, checked by a Windows CI workflow.

## 6. Important technical decisions (and their trade-offs)

| Decision | Why | Trade-off you accepted |
| --- | --- | --- |
| Local CPU inference, not a cloud API | Privacy, works offline, no cost per request | Lower accuracy than large cloud models, especially for Hindi |
| Separate Python worker, not Python embedded in Rust | Reuse the Python ecosystem; crashes are isolated | Process supervision, an IPC protocol and a bundled runtime |
| stdin/stdout NDJSON, not HTTP | No open port, nothing to secure on the network, easy to test | One request at a time; file paths instead of streamed audio |
| Temporary WAV files, not sending audio bytes over the pipe | Simple, debuggable, small protocol messages | Audio briefly touches disk (deleted afterwards; not secure erase) |
| Paste through a borrowed clipboard | Typing 20 ms per character was slow and could not carry line breaks | The clipboard must be restored; Windows still can't check focus and paste atomically |
| Typing one character at a time as the fallback, synchronous `WM_CHAR` for Notepad | Whole-string `SendInput` corrupted real text in tests | Slow insertion of long texts (at most about 50 characters per second, before checks) |
| Verbatim by default, no LLM rewrite | Don't silently change what the user said | Less polished output |
| Rolling-window preview, not true streaming | Simple and bounded (one request, 12 s window) | Preview can change, and adds work |
| Validate every input at boundaries | The worker and settings can't be tricked into downloads or bad states | A little more code |
| Measure before claiming | Quality decisions come from the same clips and references | Slower progress; some results are "mixed" |

## 7. Honest results

- **Tests:** 61 Python tests (real WAV decoding, mocked microphone and model) and 10 Rust unit tests pass locally, along with strict Clippy and the TypeScript build. Hosted Windows CI passed on earlier commits.
- **Accuracy, 15-run model matrix (20 public clips per language, CPU, INT8, VAD, 2026-12-02):** with `small` and beam 5, English WER 6.59% (CER 2.81%), Hindi 57.31% (25.07%), Hinglish 78.82% (58.42%). `tiny` and `base` were near or above 90% WER on Hindi and Hinglish. So `small` is the default: it was the most accurate in every language. Full table in [BENCHMARKS](BENCHMARKS.md).
- **Speed:** English `small` runs about 3× faster than real time (RTF 0.33). Hindi and Hinglish were slower than real time on this laptop (RTF 1.06 and 2.72).
- **End-to-end worker latency:** through the real desktop worker pipe, an English clip comes back in a median 1.81 s with `small` and 0.65 s with `base`. The worker cold-starts in about 1.6 s. The protocol adds only about 20 ms per request, so the model is the whole cost.
- **Memory and size:** peak RAM 268 / 334 / 708 MiB for tiny / base / small on English. Release exe 8.4 MiB, installer about 74 MiB, `small` weights 464 MB, downloaded separately.
- **In-app metrics:** after each dictation the app shows audio length, time from stop to transcript, recognition time, real-time speed and word count, all measured live, none estimated. In one real English dictation with `base`, it showed 5.2 s of audio, text ready 1.0 s after stop, 0.86 s recognition and 6.0× real time.
- **Earlier Hindi prompt check:** the fixed Devanagari prompt gave WER 55.60% versus 55.22% without it, and CER 22.53% versus 23.65%. That is a **mixed** result, not an improvement claim.
- **Installer:** unsigned. Install, offline worker and uninstall passed on the development machine and a fresh GitHub runner. That is not a clean consumer PC.
- **Native insertion:** passed fixed-text checks in Edge and Notepad (Hindi, emoji, 780-character strings, focus-change and password refusal). A full "speak → shortcut → typed into Notepad" check is still open.

## 8. Real challenges you can talk about

1. **"It worked" but the text was wrong (C10).** `SendInput` reported that every key was delivered, yet Notepad showed corrupted text. *Lesson:* verify the outcome, not the API's return value. *Fix:* check the target's real text in a test fixture, use synchronous `WM_CHAR` for Notepad's verified Unicode editor, and type paced single characters elsewhere.
2. **The app wouldn't quit (C7).** Closing the main window left the hidden indicator window, which kept the app and worker alive. *Fix:* closing the main window explicitly exits the app; the exit handler kills the worker.
3. **First IPC call before the state existed (C6).** The UI asked for settings before Rust had registered its state. *Fix:* register the runtime first, then create windows manually.
4. **"Offline" mode that wasn't (C2).** The library would quietly download a missing tokenizer. *Fix:* require `tokenizer.json` locally before loading, with `local_files_only=True`.
5. **The wrong microphone (C8).** Bad transcripts turned out to involve the laptop array being the Windows default instead of the headset. *Lesson:* confirm the input before blaming the model. *Fix:* show the actual device name in the status, and add preference plus fallback logic.
6. **The source audit (C17).** Six real defects: results lost after a long evaluation because the report file already existed, inference run before request validation, a disk write while holding the global lock, an unnecessary model reload when cancelling insertion, one bad device name hiding every microphone, and unhandled UI errors.
7. **A speed-up that was noise (C18).** Raising the CPU thread count looked 2.3× faster in one run. I re-ran the configurations alternately, three times each, and the "faster" setting was actually slightly slower; the laptop's own speed swings 2–4× between runs. *Lesson:* alternate A/B runs and compare medians before believing a performance win. *Outcome:* no change shipped.
8. **Fast but worse (C19).** A few Hindi clips took 50 s instead of 5 s. Per-segment data showed Whisper retrying at higher temperatures. Turning retries off made Hindi 38% faster overall but raised WER from 57.87% to 60.53% and produced repeated text on three clips. *Lesson:* a speed fix must be checked against accuracy on the same clips. *Outcome:* kept the default.
9. **An invisible character broke the installer check (C20).** The installed speech engine rejected the check's first command. Printing the raw reply showed Windows PowerShell had added a UTF-8 byte-order mark, which Python's JSON parser refuses. *Fix:* decode commands as `utf-8-sig`, add a regression test, rebuild, and re-run the full install/uninstall check. *Lesson:* print the raw response before guessing.

## 9. Known limitations (say these before the interviewer finds them)

- Hindi/Hinglish accuracy is far from production quality on the tested clips.
- Several physical checks are still open: cancelling during recognition, shutting down mid-recording, and shortcut-to-Notepad insertion with real speech.
- Not code-signed, not tested on a clean consumer machine, and the third-party licence inventory was made by the developer, not reviewed by a lawyer.
- The preview is re-transcription, not true streaming, and there is no automatic end-of-speech detection.
- Windows only, CPU only.

## 10. Pitches

**30 seconds:** "SONIQ is a privacy-first Windows dictation app. Speech recognition runs locally with Whisper through faster-whisper, so audio never leaves the laptop. I split it into a React UI, a Rust core that owns the microphone, shortcuts and safe typing into other apps, and a Python worker that keeps the model loaded. I measured accuracy with WER/CER on public Hindi clips instead of guessing, and I was careful about safety. For example, typing into other apps re-checks the focused field before every character and refuses password fields."

**2 minutes:** start with the problem (cloud dictation sends your voice to a server; Hinglish is poorly served). Walk through the three-layer architecture and the one-sentence flow (section 4). Pick **one** hard problem, such as the Notepad corruption, and explain how you found it and fixed it. End with honest numbers and what you would do next: a bigger, consented Hinglish test set, then deciding whether a larger model or fine-tuning is justified.

## 11. Likely interview questions with answers

**Q1. Why not just use a cloud speech API?**
Privacy and offline use. Dictation can include passwords, health or business information. Local inference also has no per-request cost. The price is accuracy and installer size, and I measure the accuracy rather than hide it.

**Q2. Why three languages (TypeScript, Rust, Python)? Isn't that over-engineered?**
Each one is there for a capability the others lack. Python has the speech libraries. Rust gives safe access to Windows APIs and a small native app through Tauri. React is the simplest way to build the UI inside the WebView. I avoided extra layers: no server, no database, no message broker.

**Q3. How do Rust and Python talk?**
Through the child process's stdin/stdout, one JSON object per line. Each request has an ID. Rust has a reader thread that parses responses and checks the ID and worker generation. Python caps each line at 64 KiB and fully drains an oversized one so its leftover bytes can't become a second command.

**Q4. What happens if Python crashes?**
The reader thread sees the pipe close and puts the UI in an error state with a Reload button. A Windows job object with "kill on close" makes sure the worker dies if the desktop crashes, so there are no orphans.

**Q5. How do you stop an old result from appearing after Cancel?**
Every recording increments a session number, and every worker restart increments a generation number. A response that doesn't match both is ignored. If recognition is in flight, Cancel kills and restarts the worker, because Whisper decoding can't be interrupted cleanly.

**Q6. Why is automatic typing off by default?**
Windows has no atomic "check the focused field, then type" operation. Another window could take focus in between. I re-check window, process, field ID, password status and modifier keys before each character, which shrinks the risk window but can't remove it. So manual copy is the safe default.

**Q7. Why type one character at a time?**
Tests showed that sending the whole string at once corrupted real text in Notepad and browsers, even though Windows reported success. Pacing single Unicode characters, and using synchronous messages for Notepad's editor, fixed the fixture cases. It's slower, and I chose correctness over speed.

**Q8. Explain WER.**
Word Error Rate = (substitutions + deletions + insertions) ÷ number of reference words. Reference "send the blue file", output "send blue file": one deletion out of four words, so 25%. It can go above 100% when the model invents many extra words. CER is the same calculation per character.

**Q9. Why is WER not enough for Hinglish?**
"meeting" written in Latin script and in Devanagari is the same spoken word, but WER counts it as an error. CER and human review of names, numbers and negations are also needed.

**Q10. Your Hindi WER is about 55%. Isn't that bad?**
Yes, and I say so. It is a 20-clip public benchmark with the small model on CPU. The value is that the number is honest and repeatable. It showed that tiny/base were unusable for Hindi (above 100% WER) and that my script prompt didn't clearly help. Next would be larger models and a consented, held-out Hinglish set before considering fine-tuning.

**Q11. What does INT8 mean, and why use it?**
Model weights stored as 8-bit integers instead of 32-bit floats. That means less memory and faster CPU inference, usually with a small accuracy cost. The CLI can compare `--compute-type float32` on the same clips.

**Q12. What is VAD?**
Voice Activity Detection. Silero VAD, which ships with faster-whisper, finds the speech parts so Whisper doesn't decode silence. That saves time and reduces made-up words in silence, but very quiet speech can be dropped, so it's a setting.

**Q13. How does the live preview work, and why not true streaming?**
Every 4 seconds, the last 12 seconds are re-transcribed with beam 1, with at most one request in flight. It's simple and bounded. True streaming would need incremental decoding and text stabilization, which I didn't claim or build.

**Q14. How do you keep the model offline?**
Loading uses `local_files_only=True`, and I check that `tokenizer.json` exists first, because the library would otherwise silently download it. A download needs **two** explicit permissions: the worker's `--download` start flag and a `download: true` request, and that must be a real JSON boolean, so the string `"false"` can't enable it.

**Q15. How are settings saved safely?**
They are validated (allowed models, languages and size limits), written to a temporary file in the same folder, flushed to disk, then atomically renamed over the old file. A crash mid-save can't leave half a settings file.

**Q16. How do you handle the microphone being unplugged?**
Inputs are listed again for every recording. The preferred device is used if present, otherwise the Windows default, and the preference is kept. If the device disconnects during recording, that recording fails and is discarded. It does not silently switch devices mid-sentence.

**Q17. What about memory and long recordings?**
The desktop pre-allocates a buffer for exactly 120 seconds and stops there. There is also a wall-clock limit for devices that stop sending samples. The CLI writes in 50 ms blocks straight to disk instead of holding audio in memory.

**Q18. How did you test hardware-dependent code?**
In layers. Real audio file decoding tests. Mocked microphone and model tests for failure paths. Device selection written as a pure function so it can be unit-tested. Real model integration runs with cached weights. Separate owner-guided physical microphone checks, recorded with their results. I never count a mocked test as proof that hardware works.

**Q19. What security issues did you think about?**
No network listener. Every worker input is validated before inference. Downloads need explicit permission. Transcripts are never executed and there is no transcript history. Strict Content Security Policy in the WebView. Minimal Tauri permissions. Password and read-only fields are refused. Line breaks are pasted, never typed as Enter, so a newline cannot submit a form. Dependency scans: npm and pip-audit found nothing; the Rust audit report listed zero vulnerabilities but informational warnings for a few crates.

**Q20. What did your code audit find?**
Six real defects, for example a lost evaluation report, validation that ran after expensive inference, and a disk write while holding the global lock. Each was fixed with a test where possible, and the rest were checked by compilation and lint. The details are in CHALLENGES C17.

**Q20b. How fast is it, and how did you measure performance?**
Three ways, all reproducible. A 15-run matrix (3 languages × tiny/base/small × beam 5/1) with `soniq evaluate --summary-only` gives WER, CER, real-time factor, median/p95 per clip, model load and peak RAM; `scripts/summarize-benchmarks.py` turns the reports into one table. A driver talks to the real worker over its pipe to measure what the desktop sees: English `small` returns a median 1.81 s per clip and the protocol adds about 20 ms. The app itself times stop-to-transcript for every dictation. Because laptop timing swings several times between runs, I alternate configurations and compare medians before trusting a speed result.

**Q21. What would you do next?**
Finish the physical acceptance checks. Build a consented, held-out Hinglish evaluation set. Compare the small model with larger ones and GPU on the same clips. Only then decide whether an LLM cleanup step or fine-tuning is worth its cost. Sign the installer so that Windows stops warning about it.

**Q22. If you started again, what would you change?**
I would make the UI-to-Rust state a typed enum shared through generated TypeScript types instead of strings like `"recording"`, and I'd set up the evaluation dataset on day one, because quality questions came up before I had data to answer them.

## 12. How to talk about this confidently

- **Lead with decisions, not technologies.** "I kept the model in a separate long-lived process because loading takes seconds" is stronger than "I used Python."
- **Own the limits first.** Saying "Hindi WER is around 55% on my 20-clip test, here's why and what I'd do next" earns more trust than avoiding the number.
- **Separate evidence types.** Unit test, real-model run, physical microphone check: say which one supports each claim.
- **Tell one bug story well:** symptom → wrong first guess → how you found the real cause → fix → how you verified it. C10 (Notepad corruption) and C8 (wrong microphone) are good ones.
- **Don't claim:** production readiness, Hinglish accuracy, true streaming, clean-machine install, signed releases, or that automatic insertion is perfectly safe.
- **Be clear about what you reused.** Whisper and faster-whisper do the recognition. Your engineering is the integration: safe capture, process supervision, Windows insertion, privacy boundaries, packaging and honest measurement.
