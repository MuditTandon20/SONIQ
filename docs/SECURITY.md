# Security

SONIQ handles microphone audio, dictated text, the keyboard and the clipboard. This page lists the threats it considers and the protections in the code. It is not a penetration test or a certification.

## Threat model

Malware already running as the same Windows user is out of scope: it can replace the app, the worker or the settings.

| Asset | Threat | Protection |
| --- | --- | --- |
| Audio | Upload or leftover recordings | There is no network path for audio. Recordings are temporary and deleted on completion or cancellation; stale sessions are removed at startup. |
| Transcripts | Stored history, logs or execution | No history and no log file. Text is rendered, never executed. The CLI saves text only with an explicit `--report`. |
| Inserted text | Writing into the wrong field | Field identity, focus and modifier keys are checked again right before the paste. Password, read-only and administrator windows are refused. Enter is never sent. |
| Keyboard | A hook that sees more than it should | The hook exists only while Caps Lock is the talk key. Other keys pass through without being stored, logged or forwarded. |
| Clipboard | Dictated text left behind | The clipboard is borrowed for about a second, marked as excluded from history and cloud sync, then restored. A clipboard tool that ignores the marks could still record the text. |
| Model files | A changed repository or corrupted cache | Commits and SHA-256 hashes are pinned, and exactly the listed files are required. The worker loads only listed names. |
| Python packages | Substituted or vulnerable packages | Hash-locked `requirements.lock`, audited by `pip-audit` in CI. |
| Rust and npm packages | Known vulnerabilities | Lock files, audited by `cargo audit` and `npm audit` in CI. |
| CI | A moved action tag or leaked token | Actions are pinned to commits, permissions are read-only, and checkout does not keep credentials. |
| Worker process | An inherited environment | Python path and startup variables are removed, user site-packages and Hugging Face telemetry are disabled, and a stored Hugging Face token is not sent. |
| Worker protocol | Oversized or malformed commands | Frames are limited to 64 KiB, and every field is validated before any audio is decoded. A download needs a startup flag and an explicit request. |
| WebView | Remote content or script injection | The content policy allows only bundled files, without objects, frames or forms. The capability file grants only event listening. |

## Microphone

Capture starts only through a button, the talk key or the CLI `record` command after you press Enter. Listing devices does not open a stream. A desktop recording ends after 120 seconds, on the lock screen or behind an administrator prompt.

## Browser demo

The page may load only its own files. The recognizer worker downloads model weights from Hugging Face at pinned commits; the browser does not verify their hashes. GitHub Pages cannot send response headers, so the worker has no enforced content policy and other sites can embed the page in a frame.

## Known limits

- Windows cannot check the focus and deliver input in one step, so another app could take the focus in between.
- Cancelling does not remove text that has already been inserted.
- Deleted recordings are not securely erased.
- Files that you save in a synced folder may be uploaded by that service.
- `cargo audit` lists informational warnings for unmaintained transitive crates (chrono, proc-macro-error, safemem) and for glib, which belongs to Tauri's Linux stack and is not built for Windows.
- Installers built from this source are unsigned.
