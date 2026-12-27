# Security verification

This records source checks and local evidence from 2026-11-29 onward. It is not a penetration test or certification of a public installer.

## Threat model (2026-12-06)

Security is the top priority for release. SONIQ protects these assets against these threats.

**Out of scope.** Malware already running as the same Windows user can replace the app, worker or settings, so SONIQ cannot defend against it.

**Audio**
- Threat: upload or leftover recordings.
- Protection: there is no network path for audio. Recordings are temporary, per session, and deleted on completion or cancellation. Stale sessions are removed at startup.

**Transcripts**
- Threat: stored history, logs, or execution.
- Protection: there is no history store and no log file ([D17](DECISIONS.md)). Text is rendered, never executed. A CLI report is saved only on an explicit `--report`.

**Inserted text**
- Threat: typing into the wrong field or a password field.
- Protection: the field identity, focus and modifiers are rechecked immediately before the paste, and password, read-only and administrator windows are refused. Enter is never sent. Insertion can be switched off.

**Keyboard and clipboard**
- Threat: a key hook that sees more than it should, or dictated text left on the clipboard or in clipboard history.
- Protection: the hook exists only while Caps Lock is the chosen key. It passes every other key on without storing, logging or forwarding it. The clipboard is borrowed for about a second, marked as excluded from history and cloud sync, then restored. A clipboard tool that ignores those marks could still record the text.

**Model files**
- Threat: a changed upstream repository, a mirror, or a corrupted cache.
- Protection: the commit is pinned and every file has a pinned SHA-256 in `soniq/models.py`. An exact file set is required, and the worker loads only listed names. `hinglish-prime` comes from a community account rather than the model author. Its weights were accepted only because they are byte-identical to SONIQ's own conversion of the author's pinned commit ([D19](DECISIONS.md)). The same was shown for `hinglish-swift`. `hinglish-apex` is pinned but was not compared with an own conversion ([D22](DECISIONS.md)).

**Python packages**
- Threat: a substituted or vulnerable package.
- Protection: the worker is built only from the hash-locked `requirements.lock`, and `pip-audit` runs in CI.

**Rust and npm packages**
- Threat: known vulnerabilities.
- Protection: the existing `Cargo.lock` and `package-lock.json`, plus `cargo audit` and `npm audit --omit=dev` in CI.

**CI**
- Threat: a moved action tag or a leaked token.
- Protection: actions are pinned to commit SHAs, the workflow has read-only `contents` permission, and checkout does not persist credentials.

**Worker process**
- Threat: an inherited environment redirecting imports or sending tokens.
- Protection: Python path and startup variables are removed, user site-packages are disabled, HF telemetry is off, and no stored HF token is sent.

**Worker protocol**
- Threat: oversized or malformed commands.
- Protection: 64 KiB frames and strict field types (below).

**WebView**
- Threat: remote content or script injection.
- Protection: a bundled-only CSP with no remote origins, objects, frames or forms. The capability file grants only event listen/unlisten.

## Boundaries in the current code

- Microphone capture starts only through an explicit button, shortcut or confirmed CLI `record` command. Listing devices does not open an audio stream. Rust bounds desktop recording by sample count and 120 seconds of elapsed time.
- Desktop WAV files live in temporary session directories. A shared directory handle keeps the directory alive until the capture thread finishes writing; cancellation invalidates the session and clears its preview. In-flight recognition restarts the worker. Physical capture cancellation and recording-time shutdown require their own interactive evidence; unit tests cannot establish them.
- `soniq/worker.py` reads at most 65,537 bytes at a time from binary stdin, rejects frames above 64 KiB and drains an oversized frame before reading the next command. Download/VAD/filler flags must be JSON booleans; language, hotwords and writing mode must be strings (mode from a fixed set), all checked before any audio is decoded. A model download requires both worker startup `--download` and an explicit load request. The frozen entry point uses the same parser.
- `soniq/asr.py` requires a local tokenizer before constructing the model with `local_files_only=True`. Cached recognition has no audio-upload path. Model preparation is a separate, explicit operation.
- `soniq/models.py` resolves a named model only at its pinned commit and verifies every file's SHA-256 on every load. The worker refuses paths, unpinned repositories and unlisted names before any download. Tests cover tampered, extra and missing files, the fixed revision, and unlisted names. A real offline worker loaded the cached `small` model and refused a folder path on 2026-12-06.
- Production WebView policy permits bundled scripts and IPC, with objects, frames and form submissions disabled. Development policy additionally allows the configured local Vite endpoint. The capability file grants event listen/unlisten; native application commands still validate their own inputs. This does not sandbox a compromised local Python/native dependency.
- Automatic insertion defaults on in new settings, because holding the key in a text box is the request to write there ([D23](DECISIONS.md)). Field identity, password/read-only status, focus, modifiers and session validity are checked by the native implementation. Windows cannot make checking focus and delivering input atomic. Cancellation does not retract text already delivered.
- Recognition output is rendered as text and is never executed. There is no transcript-history store. The explicit CLI `--report` option can save sample text; `evaluate --summary-only` omits sample paths, references and hypotheses from its output and report.

## Observed checks

### 2026-12-23 (local, plus the published demo)

- **Secrets.** A pattern scan of all tracked files, all 243 text and binary objects in Git history, the built frontends, the executable and 973 worker files found no credentials. GitHub's scanner reported one "Mistral AI API Key", which is the public class name `Mistral3ForConditionalGeneration` in Transformers.js. A pattern scan cannot recognise every possible secret.
- **Rust.** `cargo-audit 0.23.0` reported RUSTSEC-2026-0649, -0650 and -0659 in serde_json 1.0.154. It was updated to 1.0.157, and the yanked serde 1.0.229 crates to 1.0.230.
- **Python and npm.** `pip-audit 2.10.1` on the lock and `npm audit` (including development packages) found no known vulnerabilities. npm registry signatures verified.
- **Builder path.** The executable contained the builder's Windows profile path in panic messages. `scripts/package-app.ps1` now remaps it and fails if it is still present.
- **Demo page.** A content policy limits the page to its own files; a test request to another site was blocked. During a synthetic recording on the public page, the page's requests were downloads of its own files only, and it set no cookies or local storage. That log does not cover the recognizer worker, whose code only downloads model files. GitHub Pages cannot send response headers, so the worker has no enforced policy and the page can be framed by other sites.

### 2026-12-06 (local, before any remote CI run)

- **Python.** 70 tests and venv pip check passed. A fresh venv built only from `requirements.lock` with `--require-hashes` passed pip check and all 70 tests. `pip-audit 2.10.1` found no known vulnerabilities in the lock.
- **npm.** `npm audit --omit=dev` found 0 vulnerabilities.
- **Rust.** `cargo-audit 0.23.0` scanned 467 crates and found no vulnerabilities.
  - A yanked `pin-project-lite` 0.2.17 was updated to 0.2.19.
  - Four informational warnings remain: chrono, proc-macro-error and safemem are unmaintained, and glib is unsound. glib belongs to Tauri's Linux GTK stack and is not built for Windows.
  - Ten Rust tests, strict Clippy and rustfmt passed.
- **Frozen worker.** The rebuilt worker loaded the cached `base` model offline in 1.10 s, including hash verification. With download permission granted, it still refused an unpinned `Systran/faster-whisper-large-v3` request.
- **Not yet observed.** The updated CI workflow has not yet run remotely.

The 2026-12-02 source audit ([CHALLENGES C17](CHALLENGES.md)) re-ran these checks after its fixes: 60 Python tests, ten Rust tests, strict Clippy, frontend build and `npm audit --omit=dev` (zero findings) passed. The paragraphs below record the 2026-11-29 state.

The supported Python 3.12 environment passed 55 Python tests, including real WAV decoding/resampling, mocked microphone failure/cancellation, worker frame recovery/download authorization, script-mode forwarding and summary-report text omission. Nine Rust tests, strict all-target Clippy, Rust formatting and the TypeScript/Vite production build passed. These are separate from a real model run and physical hardware checks.

`npm audit` reported zero findings. A fresh `pip-audit` scan of the prepared Python 3.12 environment covered 41 distributions and reported no known vulnerabilities; the active `.venv` was subsequently populated offline from that same package set. The earlier Python 3.10 environment had filelock 4.1.0 and obsolete build tooling. Its passing `pip check` did not establish security or compatibility with the project's new Python requirement. The old environment is preserved under ignored artifacts, rather than used for packaging.

The existing local Rust audit report for the updated lockfile recorded zero entries in its vulnerability list and informational warnings for chrono, proc-macro-error, safemem and glib. Those warnings remain; a zero vulnerability count does not mean every target or dependency is maintained or sound. No fresh hosted CI result is claimed for the uncommitted changes.

The browser fixture verified missing-native-bridge recording refusal, four language choices, unsaved-versus-saved settings, four viewport widths and reduced motion. Its native bridge is mocked and rejects recording/download calls. It does not prove Rust IPC, capture, insertion or offline network behavior.

## Remaining release checks

Rebuilt workers and installers need checks against their exact bundled files. Historical installer hashes and offline checks in [CHALLENGES](CHALLENGES.md) apply only to those builds. Clean consumer-machine installation, signing, native-library corresponding-source review, broader speech quality and the remaining owner-guided microphone checks are still open. The scanner results above do not close those gates.

Temporary files are not securely erased, Windows owns clipboard retention after Copy, and OS sync can copy files independently of SONIQ. See [README](../README.md) for CLI storage behavior and [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md) for the exact-build redistribution boundary.
