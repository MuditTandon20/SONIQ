# Decisions

## D24 - The packaged engine contains no FFmpeg (2026-12-25)

A public download must meet the licences of everything inside it. The packaged worker included PyAV, whose Windows wheel carries FFmpeg (LGPL) and also x264 and x265 (GPL). Shipping those means supplying their exact sources, and GPL code in one process with Intel's closed math library inside CTranslate2 is a combination this project cannot clear.

The desktop app never needed them. It records mono 16-bit WAV itself, so `soniq/audio.py` now reads that format with Python's `wave` module and changes the sample rate with NumPy. No dependency was added. `faster_whisper` still imports PyAV at start, so `scripts/worker_entry.py` provides an empty module in its place, and packaging fails if an FFmpeg, x264 or x265 file is found. The Python CLI keeps PyAV for MP3 and other formats.

CTranslate2's wheel also brings `cudnn64_9.dll`, NVIDIA's closed graphics-card library. SONIQ runs on the processor only, so packaging deletes it. The packed engine gave identical text on ten of ten owner recordings with and without it.

The entry script also limits NumPy's OpenBLAS to one thread. On the owner's 12-thread laptop with Swift loaded, that lowered reserved memory from 1406 to 1052 MB; memory in use stayed near 230 MB. Nine of ten owner recordings gave identical text. The tenth changed slightly, as it does after an inaudible delay (see [BENCHMARKS](BENCHMARKS.md)).

The two readers gave almost the same samples on the owner's 30 clips (correlation 0.9999 or higher). The effect on recognition is in [BENCHMARKS](BENCHMARKS.md).

## D23 - Hold Caps Lock in any app, with a small bar on screen (2026-12-25)

The owner wants to dictate straight into WhatsApp, ChatGPT or Claude, the way Wispr Flow works. SONIQ had the parts, but had to be opened, defaulted to Ctrl+Space, typed one character at a time and had automatic insertion off. This changes D11 and D12.

**The key.** Caps Lock is the default push-to-talk key. The usual global-shortcut API cannot stop the key from also toggling capitals. `hotkey.rs` therefore installs a Windows low-level keyboard hook, but only while Caps Lock is the chosen key. Windows shows such a hook every key press. The hook compares the key code first and passes everything except Caps Lock on unread. A hold of 300 ms or more records. A shorter tap toggles capitals as always, discards what was recorded in that moment and leaves the previous transcript in place. A key pressed while the last text is still being recognized starts recording as soon as SONIQ is ready, if it is still held. On the lock screen and behind an administrator prompt a recording ends by itself, because Windows would not report the release. Any other shortcut still uses the normal API.

**The bar.** One small window at the bottom of the screen shows ready, recording with the measured level, working, typed, not typed and errors. While SONIQ waits it is only a short see-through line, as the owner asked on 2026-12-26; its first version showed the key name and a microphone all the time. It cannot take the keyboard focus, so the message box keeps it. It replaces the indicator that appeared only during a recording. Closing the main window now leaves the bar and the key active. Pointing at the bar shows how to start and a button that opens the window again. **Quit SONIQ** ends everything. With the bar switched off, closing the window exits as before.

**Pasting instead of typing.** Per-character typing (D11) needs 20 ms or more per character and cannot carry a line break safely. SONIQ now checks the field, borrows the clipboard, checks the field again, sends Ctrl+V, waits 800 ms and puts the old contents back. Text, HTML, other registered formats and pictures up to 64 MB are restored. The borrowed text is marked so that Windows clipboard history, cloud sync and well-behaved clipboard tools skip it. If the clipboard holds something that cannot be put back, such as copied files, SONIQ leaves it alone and types as before. Terminals, including those inside web-based editors such as VS Code, always get typed text and no line breaks. Enter is never sent.

**A muted microphone.** On 2026-12-26 the owner held the key, spoke and got nothing: Windows had their headset's microphone muted at 0% volume, and SONIQ showed only a short "No speech heard". A recording of a second or more that never rises above -60 dBFS is now reported as a microphone without sound, with its name. SONIQ does not change Windows' volume or mute setting.

**Which fields.** Many chat boxes do not call themselves text boxes. SONIQ also accepts web editors that offer Windows' text-editing interface. Password, read-only and disabled fields, buttons and plain page text are still refused, and so is another window or field than the one where recording began.

**On by default.** Holding the key in a message box is already the request to write there, so automatic insertion is now on in new settings. Existing settings keep their choice.

**Limits accepted.**
- A window running as administrator gets no text, and Windows does not show SONIQ the key there.
- An app that needs more than 800 ms to read the clipboard would paste the old contents instead. Nothing is sent.
- If someone switches chats, or browser tabs of the same site, inside one window while speaking, the new message box can look identical and get the text, unsent.

No dependency was added; the `windows` crate gained features only.


## D22 - One Hinglish model for English, Hindi and Hinglish in the Windows app (2026-12-25)

The owner wants to speak any of the three languages without choosing first, with Hindi in English letters.

**One mode.** Oriserve's models were trained on Hindi and Hinglish, but on the owner's ten English sentences Swift made as many errors as Whisper `small` does (3.7%). The new default language setting therefore covers all three with one model. "English only" and "Other languages" still use general Whisper.

**Pairing.** Hindi and Hinglish can only be combined with a Hinglish model, and the other settings only with general Whisper. The Preferences lists and the Rust settings both enforce it. A settings file from an earlier version with another combination is repaired when it is read: Hindi or Hinglish gets Swift, and Prime gets the Hinglish language setting it already behaved like.

**Swift is the default, Apex an option.** On the owner's 30 sentences ([BENCHMARKS](BENCHMARKS.md)) Apex made roughly half as many Hindi and Hinglish errors, but needed about 7 s or more per sentence on this laptop's CPU, against about 0.8 s for Swift. Waiting 7 s after every sentence does not suit push-to-talk.

**Where the files come from.** As with Prime (D19), the app needs a published CTranslate2 folder.
- Swift: `MSpider3/whisper-hindi2hinglish-swift-ct2` at `484362f23d657c07c2762ce1c52d7b4a7ab49d25`, Apache-2.0, 81 MB. SONIQ converted Oriserve commit `cd0d4d0` to int8 itself and got the same `model.bin`, byte for byte. The tokenizer hash is equal too; the config and vocabulary have the same content in another layout.
- Apex: `abhayhadez/anchor-hinglish-apex-ct2` at `e41e8d4018b2db4455e5945ea2384913c6c82029`, Apache-2.0, 819 MB. Its tokenizer and vocabulary equal those of Prime. Its `model.bin` was **not** compared with a conversion of our own, which would need another 1.6 GB download. The published hash is pinned and its accuracy was measured, but its origin rests on the publisher's word. The file holds weights only, not code.

**Spelling.** The worker applies the same everyday spelling as the browser demo (D21) to Hinglish models. A sentence without any clear Hindi word is left alone, because "lie" and "ham" are also English words, and so are links and words such as "IaaS". A test keeps the two word lists equal. **Original** still shows the model's own text.

## D21 - Hindi and Hinglish in English letters in the demo (2026-12-23)

The owner spoke Hindi to the demo and got Urdu script or an English translation. General Whisper `tiny` and `base` do that, and scored about 90% WER or worse on Hindi here. The owner wants Hindi words in English letters, plus a Hinglish mode.

**Models.** Hindi and Hinglish both use Oriserve's Apache-2.0 fine-tunes, which write Roman script: Swift (whisper-base size) or Apex (large-v3-turbo size). The language picker chooses the weights, so a visitor cannot pair Hindi with a model that writes another script. The ONNX files are community conversions at pinned commits; the browser does not check their hashes. Their accuracy was measured, not assumed ([BENCHMARKS](BENCHMARKS.md)).

**Choice of model.** The home screen shows Fast and Accurate with their download sizes. On the owner's 30 new sentences, Accurate roughly halved the word errors in all three languages. Fast stays the default, because 606 MB is a lot to ask of a visitor.

**WebGPU.** Apex took over five times the audio length on the CPU, so it runs only on WebGPU with 16-bit support, and the page says so when that is missing. This replaces the CPU-only runtime from D20: the runtime download grows from 14 MB to 27 MB before compression.

**Text.** Silent edges are trimmed, because Swift lost words after an opening silence. The models spell by strict transliteration (`chaahie`), so `web/speech.ts` applies everyday spellings (`chahiye`) with a fixed word list and one vowel rule. The list was extended after the owner voice test. It never adds or removes words, and "Original" shows the model's own text. It can respell a rare English word that matches the list, such as "lie".

**Microphone.** Browser noise suppression and echo cancellation are now off, because call-style processing can swallow a first word. On the owner's microphone the setting made no difference to the total errors.

**Windows app.** At the time it still wrote Devanagari for Hindi; D22 changed that.

## D20 - Mulberry theme and an in-browser demo (2026-12-23)

The owner asked for a different colour theme and a live demo to link from a resume.

**Theme.** Colours in `src/style.css` are now named variables. The glass look from D14 is replaced by flat mulberry, blush and coral. Vermilion marks only an open microphone and errors. Text is larger than before. The app icon matches.

**Layout and motion.** The sidebar became a top bar, and recording became a full-width stage. Motion is CSS only and stops under reduced-motion preferences. In the browser demo the ring draws the microphone's measured spectrum. The desktop engine does not send input levels, so there the ring shows only the state.

**Demo.** A static page cannot run the Python worker, and scripted transcripts would be fake ASR. The demo therefore runs real Whisper in the visitor's browser. `vite.web.config.ts` swaps the Tauri API for `web/bridge.ts`, which answers the same commands and events, so the interface is shared. Controls a web page cannot honour are hidden.

**Dependency.** `@huggingface/transformers` 4.3.2 (Apache-2.0) supplies feature extraction, decoding and tokenizing on ONNX Runtime Web (MIT). It is a development dependency: the desktop bundle does not contain it. The CPU-only runtime is used because it is about half the size of the default one and works in every current browser.

**Hosting.** Only the built files are published, on the `gh-pages` branch. There is no server and no analytics.

## D19 - Hinglish Prime becomes an optional pinned model (2026-12-08)

After the owner-clip comparison in D18, the owner chose Prime for accuracy over Swift for speed.

**Where users get it.** The app downloads only CTranslate2 folders from pinned Hugging Face commits. Oriserve publishes Prime only as Transformers weights. Converting them on each user's machine would need PyTorch and Transformers inside the app. Hosting our own conversion would mean a new public account and repository.

Instead, SONIQ pins a community conversion: `itsskofficial/livewhisper-hinglish-prime` at commit `94860dfb53802b9446646e95b0bdd0f3289b0fd6`, licence Apache-2.0, listing the Oriserve model as its base. It was not trusted on its word:
- Its `model.bin` LFS SHA-256 (`ba81ffad…7a23`, 3,087,284,237 bytes) matches, byte for byte, the file SONIQ converted itself from Oriserve commit `4edf7b8` (D18).
- `config.json`, `tokenizer.json` and `vocabulary.json` also have identical hashes.
- `preprocessor_config.json` differs only by `"dither": 0.0`. faster-whisper 1.2.1 drops keys that its feature extractor does not accept, so that key is not used.

Every file is pinned by SHA-256 in `soniq/models.py`. If the repository changes or disappears, the app refuses the files or fails to download them; it never loads something else.

**How it decodes.** Its model card says to decode Prime as English, and it writes Roman script. The model entry fixes `language: "en"`, and `Transcriber.decode_options` then ignores the language setting and the Devanagari script hints. The desktop shows a note saying so.

**Costs, measured on this 11.7 GB laptop with other applications open:**
- 3.1 GB download.
- 3.2 GiB peak RAM.
- RTF 0.965 across the 12 owner clips; the first clip after loading took 3.6× its length.
- A 35.8 s load, which includes hashing the 3 GB file on every load as the existing models do.

It is an option, not the default; `small` stays the default.

**Not done yet:**
- An owner-guided dictation check in the desktop app.
- A rebuilt frozen worker and installer.
- A clean-machine download through the app.

## D18 - Phase 2 candidates stay outside the app until measured (2026-12-08)

The owner approved the full Phase 2 download set and chose D: for it, because C: had little free space. Everything sits in `D:\SONIQ-models`, outside the repository, so no weights can be committed:

| Candidate | Source commit | License | Download |
| --- | --- | --- | ---: |
| large-v3-turbo, already CTranslate2 | `mobiuslabsgmbh/faster-whisper-large-v3-turbo` @ `0a363e9161cbc7ed1431c9597a8ceaf0c4f78fcf` (faster-whisper's own mapping for `turbo`) | MIT | 1.62 GB |
| Oriserve Whisper-Hindi2Hinglish-Swift (whisper-base fine-tune) | `Oriserve/Whisper-Hindi2Hinglish-Swift` @ `cd0d4d013062d542569135460a79025337df1982` | Apache-2.0 | 0.30 GB |
| Oriserve Whisper-Hindi2Hinglish-Prime (whisper-large-v3 fine-tune) | `Oriserve/Whisper-Hindi2Hinglish-Prime` @ `4edf7b8291f950e3ac4f32bdacb38c46800e77dc` | Apache-2.0 | 6.18 GB |

Each was fetched with `huggingface_hub.snapshot_download` at the exact commit.

**Conversion environment.** The Oriserve models are published in Transformers format. CTranslate2's own converter needs PyTorch and Transformers, so they were installed in a separate venv, `D:\SONIQ-models\convert-venv`: CPU-only torch 2.15.0, transformers 5.27.0, and ctranslate2 4.9.1, the same version as the app. Like the PyArrow fixture reader in D15, these are evaluation-only tools. They are not in `requirements.lock`, the worker or the installer. Both models were converted to float16 with the tokenizer and preprocessor files copied: Swift's `model.bin` is 138.5 MB and Prime's is 2.94 GB. Prime only fitted in RAM when loaded as float16 ([C21](CHALLENGES.md)).

**Not pinned yet.** None of the candidates was added to `soniq/models.py`, so the desktop worker still cannot load them. The CLI loads them only as local folders that the person names. Turbo improved accuracy but was slower than real time on this laptop. The Oriserve models write the Roman-script Hinglish the owner wants, but they have no Roman reference set to be scored against. A candidate gets pinned, with per-file SHA-256 and a license notice, only after the owner-recorded Roman-Hinglish comparison shows a benefit at acceptable speed.

**Update, same day:** that comparison now exists, on 12 owner clips ([BENCHMARKS](BENCHMARKS.md)).
- Prime scored 22.64% WER at about real time, using 3.2 GiB of RAM.
- Swift scored 38.99% WER, about five times faster than real time, using 323 MiB.
- Whisper small and turbo did not produce Roman script.

The owner then chose Prime; see D19.

## D17 - Security-first production baseline (2026-12-06)

The owner made security the top priority for a free Microsoft Store release, with no money to be spent.

**Pinned models.** `soniq/models.py` is the only list of named models. Each entry fixes a Hugging Face commit, a license, and the SHA-256 of every file. `resolve` asks faster-whisper's existing downloader for that commit, and only for an explicit download. It then requires the folder to contain exactly those files, each with the pinned hash, before CTranslate2 sees it. The model.bin hashes match the Hub's published LFS SHA-256 at those commits. The smaller files were hashed from the cached copies; their sizes match the Hub.

The desktop worker accepts only these names, never a path or another repository. The CLI still accepts a local folder that the person names explicitly, for research. Hashing `small` (about 484 MB) added roughly half a second, giving a 1.7 s offline load in one measurement. Checking on every load avoids a tamperable verification stamp. No dependency was added; `hashlib` is standard library.

**Hash-locked Python packages.** `requirements.lock` pins the exact tested 39-package set with PyPI SHA-256 hashes. CI and the installer workflow install it with `--require-hashes`, then install SONIQ itself with `--no-deps --no-build-isolation`, so no unhashed package enters the worker. The lock was produced with `uv pip compile` from `pip freeze` of the tested venv, so versions are unchanged. `uv` remains a development tool only. A fresh venv built from the lock passed pip check and the full test suite.

**Vulnerability audits in CI.** CI now fails on known vulnerabilities:
- `pip-audit` scans the lock;
- `npm audit --omit=dev` scans the runtime JavaScript packages;
- `cargo audit` scans `Cargo.lock`.

These are CI tools, not application dependencies. Unmaintained-crate warnings are reported but do not fail the build; they stay listed in [SECURITY](SECURITY.md). GitHub Actions are pinned to commit SHAs, and checkout no longer keeps the token.

**Worker environment.** The worker no longer inherits `PYTHONPATH`, `PYTHONHOME`, `PYTHONSTARTUP` or `PYTHONUSERBASE`, and user site-packages are disabled. Hugging Face telemetry is disabled, and an HF token stored on the machine is not sent with model downloads. A redirected `HF_ENDPOINT` can still make a download fail, but it cannot change what loads, because of the pinned hashes.

**No diagnostic log file.** The plan proposed a rotating local log. It was not added: every failure already appears in the app, and a persisted log would be a new store where transcript text or paths could leak. Reconsider only if a real support case cannot be diagnosed from the on-screen message.

## D16 - Audit fixes stay inside existing boundaries (2026-12-02)

The source audit in [CHALLENGES C17](CHALLENGES.md) fixed defects without new dependencies, layers or abstractions. Validation moved to the worker's existing request boundary; the CLI reuses one non-overwriting report writer; the runtime lock is released around one disk write. The phase field stays a string shared with React rather than becoming a new enum, because that would widen the change without fixing an observed defect. The `windows` crate lost one unused feature. Stringly-typed phases and the hand-built JSON requests remain candidates for a typed protocol only if they cause a real bug.

## D15 - Explicit script modes, bounded worker input and supported runtime (2026-11-29)

Hindi and Hinglish are separate choices. Both select Whisper's Hindi decoder; Hindi supplies a short fixed Devanagari example, while Hinglish supplies a fixed mixed-script example. English and auto-detection receive no initial prompt. These are decoder hints, not an LLM rewrite, transliteration guarantee or use of previous transcripts. Cached-model same-clip comparisons and their limitations belong in [BENCHMARKS](BENCHMARKS.md). Existing saved model preferences are preserved; the unfinished change to the new-profile default selects small. Python CLI defaults remain base.

The worker now limits binary input frames to 64 KiB and drains rejected oversized frames, so their suffix cannot become another command. Strict boolean validation avoids treating the string `"false"` as download authorization. Downloads require a startup flag as well as the load-request flag; the native launcher passes it only for the explicit Download action. The frozen entry point and source worker share that boundary. No dependency was added for these changes.

PyAV is now declared directly because `audio.py` imports it; the existing tested wheel family is bounded to `>=17.1,<18`. It was already a faster-whisper dependency. `filelock>=4.2.1` makes the patched model-cache locking requirement explicit following the local dependency scan; `setuptools>=84.1` raises the build-tool floor. This raises the Python minimum to 3.11, with 3.12 used in CI and local verification. The prepared 3.12 package set was reused offline to repair the active Python 3.10 environment, whose old files remain under ignored artifacts. No model weights were fetched for that runtime repair. `uv` and `pip-audit` are development tools, not application dependencies.

The public fixture preparation helper uses the standard library for FLEURS and a separate evaluation-only PyArrow installation for the CoSHE Parquet file. PyArrow is not imported by the application or added to its runtime dependencies. Fixtures and provenance stay ignored. FLEURS attribution/license is CC-BY-4.0; the CoSHE/Soket Labs subset redistributed by Trelis is CC-BY-NC-4.0. Neither dataset is bundled or used for training.

Preferences keep a draft separate from the saved session settings. A failed save leaves the draft available; unsaved selections do not mislabel the active model/language, and downloads are disabled while a draft is pending. Session directories are shared with the capture thread so cancellation cannot remove a directory while that thread is writing its WAV. The elapsed-time recording limit also covers devices that stop delivering samples. Physical interruption/shutdown evidence remains a separate gate.

## D1 — Python CLI before desktop integration

Requirement: establish working ASR and measurable quality. Simplest solution: one Python process and CLI arguments. Rejected Tauri, servers and worker IPC until a UI needs them. Cost: blocking commands and no global shortcut. Evidence: current pipeline has no interprocess communication requirement. Reconsider after real microphone and recognition checks pass.

## D2 — faster-whisper on CPU int8

Requirement: local multilingual inference on consumer Windows hardware. Use the requested faster-whisper/CTranslate2 stack with a reusable model. CPU avoids CUDA installation. Base is the initial balanced candidate; tiny is a cheaper comparison, not an asserted accuracy winner. Cost: native wheels, model weights, and sizeable transitive dependencies (including ONNX Runtime even with VAD disabled). Evidence: detected i5-12450HX, 12 logical CPUs and about 11.7 GiB RAM; actual evaluation results are recorded separately. Reconsider the model/compute type using the same measured corpus. See [upstream usage and lazy segments](https://github.com/SYSTRAN/faster-whisper).

## D3 — sounddevice plus standard-library WAV

Requirement: enumerate and record Windows microphones. sounddevice supplies PortAudio bindings; the standard library cannot capture microphones portably. `wave`, temporary files and a bounded read loop avoid an additional file-format library and unbounded RAM buffers. Cost: PortAudio device/driver behavior and explicit timed recordings. Evidence: automated WAV and failure-path tests; physical capture still needs interactive verification. Reconsider control flow for desktop push-to-talk. [Raw stream documentation](https://python-sounddevice.readthedocs.io/en/latest/api/raw-streams.html).

## D4 — NumPy, PyAV and jiwer

Requirement: resample input, validate samples, calculate reproducible error metrics. Reuse PyAV already installed by faster-whisper; declare NumPy directly because our code uses it. jiwer provides tested edit-distance metrics rather than a custom implementation. Cost: numerical and metric packages; no pandas or experiment server. Evidence: real resampling tests and known-answer WER/CER checks. Reconsider only when dataset analysis exceeds JSON reports. [jiwer semantics](https://github.com/jitsi/jiwer).

## D5 — pytest, CLI arguments and opt-in downloads

Requirement: repeatable failure-boundary tests, minimal configuration and offline runtime. pytest is development-only. CLI arguments avoid a settings persistence layer; no settings file is created. Downloads are disabled unless requested. Cost: first-use model preparation and explicit command arguments. Evidence: offline flag propagation and invalid configuration tests. Reconsider settings persistence when the desktop UI needs saved preferences. No extra runtime abstraction is introduced beyond the reusable Transcriber.

Model resolution uses faster-whisper's existing downloader and checks for tokenizer.json before constructing WhisperModel. This prevents upstream's missing-tokenizer network fallback even for a supplied local directory. See [upstream constructor](https://github.com/SYSTRAN/faster-whisper/blob/master/faster_whisper/transcribe.py). We add no separate download client.

## D6 — Desktop stack and native audio

Requirement: responsive Windows dictation, now authorized by the owner. Use Tauri v2, React/TypeScript, plain CSS and React state; reject a hosted product or local server. CPAL captures native audio; hound writes WAV; tempfile owns sessions and atomic settings. Windows bindings provide focused-control metadata, clipboard/input, single-instance mutex and kill-on-close worker jobs. Standard Rust APIs do not cover these OS capabilities. Cost: Rust/MSVC/Node build tooling, native failure cases and WebView2. Evidence: frontend typecheck/build and Python real-ASR checks pass; native results are recorded separately. Reconsider based on measured startup, packaging or maintenance costs, not speculative abstractions.

## D7 — Supervised NDJSON worker

Requirement: keep inference off the UI thread and reuse weights. One stdin/stdout worker with temporary WAV paths is sufficient; reject HTTP/WebSocket infrastructure and multiple inference processes. Cost: session IDs, worker generations, cleanup and packaged runtime. Evidence: real source-worker and frozen-worker load/transcribe/shutdown checks pass. Reconsider binary transport only if benchmarks show path/file overhead matters.

## D8 — Conservative correction and optional VAD

Requirement: useful formatting without hidden factual rewrites. Verbatim default, recoverable raw text, optional whitespace/filler/paragraph cleanup and ASR hotword hints. Numeric/recognizable technical text bypasses cleanup. Silero is already provided by faster-whisper/ONNX Runtime, so no extra VAD dependency is added. Cost: quiet speech can be omitted; filler removal can be unsuitable for some names; hints do not guarantee spelling. Evidence: regression cases and real VAD inference. No LLM candidate has demonstrated a fixed-set quality/latency improvement, so none is enabled. Reconsider with a held-out correction corpus.

## D9 — Bounded optional preview and experiments

Requirement: preview speech before stop without an unbounded queue. Use one in-flight preview, four-second cadence and twelve-second context; final full-clip ASR remains authoritative. Cost: repeated work, unstable partials and possible final latency. Evidence: real 4/8/12-second independent-chunk comparisons with/without VAD showed more aggregate work and punctuation variation with shorter chunks on one clip. This does not prove an optimal context or multilingual quality. Keep preview off by default; reconsider stabilization/endpointing after broader measurements.

## D10 — Packaging and checks

Requirement: install without a separate Python environment and keep verification repeatable. Packaging-only PyInstaller produces an onedir resource, avoiding extraction of the inference runtime on every launch; Tauri NSIS installs per user. Windows GitHub Actions runs local checks once published. Cost: installer size, native DLL/license review, unsigned builds and clean-machine verification. Evidence: frozen worker runs real ASR; installer and remote CI results must be observed separately. No Docker, updater or telemetry is added. Reconsider signing/updates for a public stable release.

The release resource map also installs the application's `LICENSE`, `docs/THIRD_PARTY_NOTICES.md` and supplementary `docs/licenses/` next to the worker. This uses Tauri's existing resource mechanism and adds no dependency. Bundling notices is separate from completing the exact-build redistribution audit. Keep the application closed throughout packaging to avoid a live executable interfering with bundling.

## D11 - Verified native text delivery

Actual Notepad and browser fixtures corrupted or dropped text despite a successful whole-string `SendInput` return. Modern Notepad's verified Unicode `RichEditD2DPT` window now receives synchronous `WM_CHAR` messages with a one-second timeout. Other supported fields receive one Unicode scalar per `SendInput` call, with 20 ms pacing; surrogate pairs stay together. Both paths recheck the field identity, modifiers and current session before each character. Failures after a delivery attempt warn about partial insertion. Cancel cannot retract already delivered text. This uses the existing Windows crate, adds no dependency, and deliberately trades insertion speed for observed fixture correctness. It still cannot guarantee acceptance by every target application.

The optional acceptance helper compiles the production native module and accepts fixed test cases only. The PowerShell harness controls newly created test windows and inspects only their fixture contents. It never opens a microphone or uses ASR. `scripts/inventory-worker.py` uses the standard library to hash actual frozen binaries and inventory bundled license evidence; its report is not a complete redistribution audit.

## D12 - Automatic microphone fallback and two-key default shortcut

The microphone setting is now a preference, not a requirement that prevents recording after unplugging a headset. `capture::start` enumerates input devices on each explicit recording, uses the preferred name if present, and otherwise asks CPAL for the current Windows default input. The fallback is not saved over the preference, so reconnecting the headset restores it on the next recording. An empty preference follows Windows. Do not guess device priority from brand names, switch to another microphone mid-capture, or start listening to discover the loudest device. Available-but-busy or unsupported inputs still report their actual opening error. This uses existing CPAL APIs and adds no dependency.

The recording status names the actual opened device. Preferences refresh device metadata on page entry and app focus without opening a stream, and retain an unavailable preference visibly in the list. A small shared selection function allows connected/disconnected/reconnected and changed-default tests without opening real hardware. Those tests are not physical microphone acceptance.

New settings default to Ctrl+Space, satisfying the owner's two-key request. Existing custom shortcuts are preserved when reading settings; this owner's active shortcut was explicitly changed to Ctrl+Space while the app was closed, retaining every other preference. Native startup still checks whether the shortcut can be registered. No model initialization, Python CLI behavior, dependency or recognition setting changed.

## D13 - SONIQ project identity (2026-11-26)

The owner requested the SONIQ name across the current project and GitHub. App/window titles, identifier, mutex and generated executables use SONIQ/soniq; the Python distribution, import package and console command are `soniq`, and the speech worker is `soniq-worker`. Existing CLI subcommands and recognition settings remain unchanged. GitHub's repository was renamed in place rather than recreated, preserving its commits and verification links. Historical benchmark measurements/hashes remain historical evidence, not a new recognition claim for the SONIQ vocabulary term.

Only project-package metadata and entry points were reinstalled in the existing venv with `--no-deps`. The already-declared isolated setuptools build environment built the renamed wheel; application dependencies and cached speech models were retained. The frozen worker was rebuilt because its Python import namespace changed. No new dependency was introduced. The neutral microphone icon was inspected and retained because it contains no old name or lettering.

After owner authorization to discard the volatile preview, the previous app was closed normally. Saved preferences were copied atomically to the new identifier's settings directory, preserving all fields except the product-name vocabulary spelling. No recordings, transcript data, model weights or WebView history were migrated. Existing pre-rebrand settings are left intact outside the repository; no compatibility import package or old-name CLI is published in the renamed source.

## D14 - Glass desktop interface (2026-11-27)

The owner requested an interface inspired by a supplied pearl/blue dashboard, with animation and dimensional controls. The existing React app now uses layered CSS gradients, borders, inset/drop shadows and perspective for depth. Plain CSS keyframes animate card entry, recording decoration and the actual transcribing state. No WebGL renderer, animation library, network font, image service or new dependency is needed. The recording ribbon is a decorative state indicator, not an amplitude meter. Reduced-motion preferences suppress animations and transitions. The setup panel reads existing model/language/writing/insertion settings rather than inventing activity metrics or storing transcript history.

The existing capture, cancellation, recovery, clipboard and preferences command handlers are retained. LinkedIn drafts describe the implemented features and unresolved quality/release gates. The connected LinkedIn tool exposes people search only, so no publishing or profile mutation can be performed through it. Screenshots and social artwork belong under ignored artifacts/linkedin, not in Git.
