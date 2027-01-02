# Design decisions

The choices that shaped SONIQ, why they were made and what they cost.

## Desktop stack

Tauri 2 with React and plain CSS keeps the interface small and uses the system WebView2. Rust owns everything close to Windows: CPAL captures audio, hound writes WAV, tempfile owns recording sessions and atomic settings, and the `windows` crate provides focus metadata, clipboard, input, the single-instance mutex and the worker's job object. The cost is a Rust, MSVC and Node toolchain.

## Supervised Python worker

Recognition runs in one Python process, outside the UI thread, so the model is loaded once and reused. Messages are newline-delimited JSON over stdin/stdout, and audio is passed as the path of a temporary WAV. This adds about 20 ms per request, so a server or binary transport is not worth its complexity. Session IDs and worker generations discard late results. A kill-on-close job object ends the worker if the app crashes.

## faster-whisper on CPU with INT8

CTranslate2 runs multilingual Whisper on ordinary laptops without a CUDA installation. INT8 is the default and float32 remains available for comparison. Silero silence filtering comes with faster-whisper, so it adds no dependency.

## Pinned models and packages

`soniq/models.py` is the only list of named models. Each entry fixes a Hugging Face commit, a license and the SHA-256 of every file, and a folder must match exactly before it is loaded. Checking on every load costs about half a second for `small` and avoids a stamp file that could be tampered with. The desktop worker accepts only these names. The CLI also accepts a local folder that you name explicitly.

Python packages are installed from `requirements.lock` with hashes required. GitHub Actions are pinned to commits, and CI fails on known vulnerabilities in Python, npm and Rust dependencies.

## One Hinglish model for three languages

General Whisper writes Hindi in Devanagari or Urdu script, or translates it. Oriserve's fine-tuned models write it in English letters. On 10 English sentences Swift also matched Whisper `small` (3.7% word errors), so the default setting uses one model for English, Hindi and Hinglish.

Swift is the default because it takes about 0.8 s per sentence. Apex makes roughly half as many Hindi and Hinglish errors but needs about 7 s or more on the same laptop. The interface and the Rust settings both prevent pairing Hindi or Hinglish with a general model.

The app needs CTranslate2 files, which Oriserve does not publish, so community conversions are pinned:

| Model | Conversion | Evidence |
| --- | --- | --- |
| Swift | `MSpider3/whisper-hindi2hinglish-swift-ct2` | `model.bin` is byte-identical to our own conversion of Oriserve's commit `cd0d4d0` |
| Prime | `itsskofficial/livewhisper-hinglish-prime` | `model.bin` is byte-identical to our own conversion of Oriserve's commit `4edf7b8` |
| Apex | `abhayhadez/anchor-hinglish-apex-ct2` | Hash pinned and accuracy measured, but not compared with our own conversion |

The models spell by strict transliteration (`chaahie`). A fixed word list and one vowel rule produce everyday spelling (`chahiye`) without adding or removing words. Sentences without a clear Hindi word are left alone. **Original** shows the model's own text.

## Caps Lock as the talk key

The normal global-shortcut API cannot stop Caps Lock from also toggling capitals, so `hotkey.rs` installs a low-level keyboard hook, only while Caps Lock is the chosen key. It compares the key code first and passes every other key on. Holding for 300 ms or more dictates; a shorter tap toggles capitals as usual. Other shortcuts use the normal API.

## Pasting instead of typing

Typing character by character needs at least 20 ms per character and cannot carry a line break safely. SONIQ checks the field, borrows the clipboard, checks again, sends Ctrl+V, waits 800 ms and restores the old contents. The borrowed text is marked so that clipboard history and cloud sync skip it.

If the clipboard holds something that cannot be restored, such as copied files, SONIQ types instead. Terminals always get typed text without line breaks. Modern Notepad corrupted queued input, so its verified editor window receives synchronous `WM_CHAR` messages.

Accepted limits:

- Windows running as administrator receive no text.
- An app that needs more than 800 ms to read the clipboard would paste the old contents.
- If you switch chats inside one window while speaking, a box that looks identical can receive the text, unsent.

## Microphone fallback

The saved microphone is a preference. If it is missing, the recording uses the current Windows default without changing the preference, so a reconnected headset is used again. SONIQ never changes devices during a recording. A recording of a second or more that stays below -60 dBFS is reported as a muted microphone.

## Conservative text cleanup

Verbatim is the default. Optional cleanup only adjusts whitespace, removes "um" and "uh", and breaks paragraphs at sentences. Text with digits, paths, links or code is left as it is. No language model rewrites the transcript, because none has shown a measured benefit.

## Optional live preview

A preview transcribes the last 12 seconds at most every four seconds, with one request in flight. It may change and is never inserted; the final result always uses the whole recording. It repeats work, so it is off by default.

## No FFmpeg in the package

PyAV's Windows wheel carries FFmpeg (LGPL) and x264/x265 (GPL), which the desktop app does not need. The worker reads SONIQ's own mono 16-bit WAV files with Python's `wave` module and resamples them with NumPy. `scripts/worker_entry.py` replaces PyAV with an empty module, and packaging fails if an FFmpeg, x264, x265 or NVIDIA file is found. The CLI keeps PyAV for MP3 and other formats.

## Browser demo with real recognition

A static page cannot run the Python worker. `vite.web.config.ts` swaps the Tauri API for `web/bridge.ts`, which answers the same commands and runs Whisper through Transformers.js in a Web Worker. Apex needs WebGPU with 16-bit support, because it is too slow on a processor. Only built files are published, without a server or analytics.
