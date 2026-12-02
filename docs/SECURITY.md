# Security verification

This records source checks and local evidence on 2026-11-29. It is not a penetration test or certification of a public installer.

## Boundaries in the current code

- Microphone capture starts only through an explicit button, shortcut or confirmed CLI `record` command. Listing devices does not open an audio stream. Rust bounds desktop recording by sample count and 120 seconds of elapsed time.
- Desktop WAV files live in temporary session directories. A shared directory handle keeps the directory alive until the capture thread finishes writing; cancellation invalidates the session and clears its preview. In-flight recognition restarts the worker. Physical capture cancellation and recording-time shutdown require their own interactive evidence; unit tests cannot establish them.
- `soniq/worker.py` reads at most 65,537 bytes at a time from binary stdin, rejects frames above 64 KiB and drains an oversized frame before reading the next command. Download/VAD/filler flags must be JSON booleans; language, hotwords and writing mode must be strings (mode from a fixed set), all checked before any audio is decoded. A model download requires both worker startup `--download` and an explicit load request. The frozen entry point uses the same parser.
- `soniq/asr.py` requires a local tokenizer before constructing the model with `local_files_only=True`. Cached recognition has no audio-upload path. Model preparation is a separate, explicit operation.
- Production WebView policy permits bundled scripts and IPC, with objects, frames and form submissions disabled. Development policy additionally allows the configured local Vite endpoint. The capability file grants event listen/unlisten; native application commands still validate their own inputs. This does not sandbox a compromised local Python/native dependency.
- Automatic insertion defaults off. Field identity, password/read-only status, focus, modifiers and session validity are checked by the native implementation. Windows cannot make checking focus and delivering input atomic. Cancellation does not retract characters already delivered.
- Recognition output is rendered as text and is never executed. There is no transcript-history store. The explicit CLI `--report` option can save sample text; `evaluate --summary-only` omits sample paths, references and hypotheses from its output and report.

## Observed checks

The 2026-12-02 source audit ([CHALLENGES C17](CHALLENGES.md)) re-ran these checks after its fixes: 60 Python tests, ten Rust tests, strict Clippy, frontend build and `npm audit --omit=dev` (zero findings) passed. The paragraphs below record the 2026-11-29 state.

The supported Python 3.12 environment passed 55 Python tests, including real WAV decoding/resampling, mocked microphone failure/cancellation, worker frame recovery/download authorization, script-mode forwarding and summary-report text omission. Nine Rust tests, strict all-target Clippy, Rust formatting and the TypeScript/Vite production build passed. These are separate from a real model run and physical hardware checks.

`npm audit` reported zero findings. A fresh `pip-audit` scan of the prepared Python 3.12 environment covered 41 distributions and reported no known vulnerabilities; the active `.venv` was subsequently populated offline from that same package set. The earlier Python 3.10 environment had filelock 4.1.0 and obsolete build tooling. Its passing `pip check` did not establish security or compatibility with the project's new Python requirement. The old environment is preserved under ignored artifacts, rather than used for packaging.

The existing local Rust audit report for the updated lockfile recorded zero entries in its vulnerability list and informational warnings for chrono, proc-macro-error, safemem and glib. Those warnings remain; a zero vulnerability count does not mean every target or dependency is maintained or sound. No fresh hosted CI result is claimed for the uncommitted changes.

The browser fixture verified missing-native-bridge recording refusal, four language choices, unsaved-versus-saved settings, four viewport widths and reduced motion. Its native bridge is mocked and rejects recording/download calls. It does not prove Rust IPC, capture, insertion or offline network behavior.

## Remaining release checks

Rebuilt workers and installers need checks against their exact bundled files. Historical installer hashes and offline checks in [CHALLENGES](CHALLENGES.md) apply only to those builds. Clean consumer-machine installation, signing, native-library corresponding-source review, broader speech quality and the remaining owner-guided microphone checks are still open. The scanner results above do not close those gates.

Temporary files are not securely erased, Windows owns clipboard retention after Copy, and OS sync can copy files independently of SONIQ. See [README](../README.md) for CLI storage behavior and [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md) for the exact-build redistribution boundary.
