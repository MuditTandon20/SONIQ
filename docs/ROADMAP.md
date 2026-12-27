# Roadmap

## Dictation into any app - 2026-12-25 (resume here)

Branch `windows-hinglish`, version 0.3.0. Hold Caps Lock in any app, speak English, Hindi or Hinglish, and the text is pasted there ([D22](DECISIONS.md), [D23](DECISIONS.md)). A small bar stays on screen.

- On 2026-12-26 version 0.3.0 was installed on the owner's computer, in `%LOCALAPPDATA%\SONIQ`. The earlier preferences are beside the new ones as `settings-before-0.3.0.json`.
- The installer remembers its last folder. `check-installer.ps1` left its Temp folder there, so the first installation landed in Temp; it was moved, and the script now restores the remembered folder. On 2026-12-25 that script also stopped once because Windows refused to start the uninstaller ("Access is denied"). The same uninstaller worked minutes later and again on 2026-12-26; the cause is unknown.
- Checked: unit tests, strict Clippy, both page builds, and the packaged worker offline on ten owner recordings. A separate code review found eleven defects; ten were fixed. The eleventh is intended: someone who never saved preferences gets the new defaults.
- Live on 2026-12-26 in the installed app: the owner held Caps Lock, spoke into a Bluetooth headset and confirmed that the right text arrived in the right place. At first nothing came, because Windows had that microphone muted at 0% volume; SONIQ now says so. Which apps the owner tried was not recorded. They want hold-to-talk only, not tap-to-start.
- **Not checked yet:** WhatsApp, ChatGPT and Claude one by one; `scripts/check-native-insertion.ps1` with its new clipboard cases, which types and uses the clipboard and needs the computer to itself for a few minutes; downloading Swift or Apex from inside the app.
- On 2026-12-27 the owner asked to publish, and chose the source code and the browser demo only. The installer is **not** published: giving it out means accepting Intel's and NVIDIA's distribution terms, and the owner decided against that. The licence texts are in the source anyway ([notices](THIRD_PARTY_NOTICES.md)), and a self-built installer shows its terms first. If this changes, `RELEASE-0.3.0.md` is the draft for the release page.
- The owner also asked to delete unused models. Show the list with sizes and wait for a clear yes.

## Roman-script Hindi and Hinglish in the demo - 2026-12-23

The demo now has English, Hindi and Hinglish buttons, and writes Hindi speech in English letters ([D21](DECISIONS.md), [BENCHMARKS](BENCHMARKS.md)). An owner clip played through a synthetic microphone was transcribed end to end with Swift, and the English sample still worked. The owner then recorded 30 new sentences on a physical microphone through a separate local page; results are in [BENCHMARKS](BENCHMARKS.md). The demo page itself has not been checked with a physical microphone by the developer. Next: consider Apex for the Windows app.

## Theme and browser demo - 2026-12-23

Branch `web-demo` adds the mulberry theme and the browser demo ([D20](DECISIONS.md)). In a Chromium browser the demo transcribed the JFK sample correctly with `tiny` and `base`. Recording, cancelling a recording, cancelling a transcription and refused microphone access were checked with a synthetic audio stream, not a physical microphone. Hindi in the demo, Safari and Firefox were not checked. The Hinglish Prime desktop check below is still the next engineering step.

## Phase 2 started - 2026-12-08 (resume here)

**Paused by the owner on 2026-12-08**, after commit `eb01850` on branch `production-readiness`. Nothing is pushed. Resume with the desktop check of Hinglish Prime; it was started but not finished.

- The debug app opened and showed the expected `Cannot load model 'base'` error, because the test cache holds only Prime. The owner had not yet chosen Hinglish Prime, saved, or dictated. The app was closed, and the owner's saved settings (base, English) are unchanged.
- To restart the check without downloading 3 GB, run from the repository:
  `$env:HF_HUB_CACHE='D:\SONIQ-models\pin-check-cache'; $env:HF_HUB_OFFLINE='1'; npm run desktop`.
  That cache holds hard links to the verified Prime files in `D:\SONIQ-models\ct2\hindi2hinglish-prime-4edf7b8`, plus the community `preprocessor_config.json`. Its pinned hashes passed in the source worker.
- In the app: open Preferences, choose "Hinglish Prime · Roman script", save, wait about 40 s for loading, then dictate one Hinglish sentence.
- Afterwards, switch the model back to Base. The installed v0.2.0 app predates this change and rejects `hinglish-prime` as an invalid setting.
- The laptop microphone was unmuted and set to 80% on 2026-12-08 ([C22](CHALLENGES.md)). The saved headset preference is absent, so capture falls back to the Windows default input.

The owner said to continue and approved the full Phase 2 download set, stored on D: outside the repository. The project itself moved from OneDrive to `D:\Projects\SONIQ`; the old copy was deleted after the D: copy passed its checks.

Done, measured on the existing 20-clip public sets (details in [BENCHMARKS](BENCHMARKS.md), choices in [D18](DECISIONS.md), problems in [C21](CHALLENGES.md)):
- `large-v3-turbo` roughly halved Hindi WER against `small` (29.60% vs 57.31%) and lowered Hinglish WER (59.65% vs 78.82%). On this 11.7 GB laptop it ran slower than real time (Hindi RTF 3.28), so it is not yet a desktop default.
- Oriserve Hindi2Hinglish Swift and Prime were converted to CTranslate2. Both write Roman-script Hinglish. Swift is fast (RTF 0.233); Prime is slow (RTF about 3 on two clips) and looped once on a repeated word.
- The microphone was used only for the owner recordings below, each started by the owner.

- The owner recorded 12 Roman-Hinglish sentences through the laptop microphone; the first take was silent because Windows had the input muted ([C22](CHALLENGES.md)). The Roman-script results are below.

| Model | WER | CER | RTF |
| --- | ---: | ---: | ---: |
| Prime | **22.64%** | **10.97%** | 0.965 |
| Swift | 38.99% | 19.07% | 0.209 |
| small and turbo | over 100% | 67–82% | |

Whisper small and turbo write Devanagari in `hinglish` mode, or translate into English in `en` mode, so they do not produce Roman Hinglish. This is one speaker and 12 clips; see [BENCHMARKS](BENCHMARKS.md).

Next:
1. The owner chose Prime, and it is now pinned as the optional `hinglish-prime` model ([D19](DECISIONS.md)). The source worker loaded it offline and transcribed an owner clip. Still to do: an owner-guided desktop dictation check, then a rebuild of the frozen worker and installer. Compare against Wispr Flow if the owner provides its output for the same 12 clips.
2. Re-measure turbo speed with more free RAM before deciding whether to pin it as an optional desktop model for Devanagari Hindi.
3. Phase 3 (Store) as below.

## Production readiness - 2026-12-06 (paused; superseded above)

**Paused by the owner on 2026-12-06** after the Phase 1 commit `c88879c` on branch `production-readiness`. Nothing is pushed. Phase 2 has not started: no model or dataset downloads were made, and no microphone was used. When the owner says to continue:
1. Ask again for the go-ahead on the Phase 2 downloads (about 6–8 GB), or start Phase 3 first if the owner prefers.
2. Do not redo Phase 1.

The owner chose:
- a free, open-source release through the Microsoft Store;
- security as the top priority;
- better Hindi/Hinglish accuracy, with Roman-script Hinglish output and the goal of beating Wispr Flow on the same clips;
- CPU by default, with optional GPU;
- no spending, so ready-made open models only.

The running cost is ₹0 a year.

**Phase 1 (security) is done locally** on branch `production-readiness`. See [D17](DECISIONS.md) and [SECURITY](SECURITY.md).
- Pinned, hash-verified models.
- Worker loads only listed models.
- Hash-locked Python packages.
- pip/npm/cargo vulnerability audits and SHA-pinned actions in CI.
- Hardened worker environment.
- Yanked crate replaced.
- No log file, by decision.

The updated CI has not yet run remotely.

Next:
1. **Phase 2 (Hindi/Hinglish).** Build the evaluation set: licensed public Hindi plus consented Roman-Hinglish clips recorded by the owner. Then measure open CTranslate2-compatible candidates: large-v3-turbo, Oriserve Whisper-Hindi2Hinglish (Apache-2.0), and others once their licenses are checked. Multi-GB model downloads need the owner's go-ahead.
2. **Phase 3 (Store).**
   - Close the physical gates.
   - MSIX packaging with `makeappx`; the Windows SDK and WACK are present, and Developer Mode is on.
   - Privacy page.
   - Licensing review.
   - Clean-VM pass.

## Metrics and efficiency pass - 2026-12-02 (paused; resume here)

Done: 15-run model matrix (English/Hindi/Hinglish × tiny/base/small × beam 5/1) and real-worker latency, published in [BENCHMARKS](BENCHMARKS.md) and the README. `scripts/summarize-benchmarks.py` (standard library) builds the table. Evaluation reports now include whole-process peak memory. The desktop shows per-dictation audio length, stop-to-transcript time, recognition time, real-time speed and word count, cleared on new sessions and cancellation. Investigated and rejected, with evidence: CPU thread tuning ([C18](CHALLENGES.md)) and decoder fallback changes ([C19](CHALLENGES.md)). `small` stays the default.

Verified: 60 Python tests, venv pip check, strict Clippy, rustfmt, 10 Rust tests, frontend build, `git diff --check`, and a mocked-bridge browser layout check at desktop and 760-pixel widths.

Continued the same day: the release executable (8,777,216 bytes) and unsigned installer (77,276,429 bytes) were rebuilt. The installer check first failed on a byte-order mark ([C20](CHALLENGES.md)); after the worker fix and a new test (61 Python tests), it passed install, notice hashes, offline frozen worker and uninstall. In an owner-started English dictation with `base` through a headset, the app showed 5.2 s audio, ready 1.0 s after stop, 0.86 s recognition, 6.0× real time, 13 words and 1.2 s model load.

Next: optionally finish the Hinglish fallback check; evaluate terminology hints for product names; the earlier physical gates (cancellation during inference, shutdown mid-recording, shortcut-to-target insertion) remain open. Nothing committed or pushed.

## Source audit - 2026-12-02

The owner requested a full engineering/security review with real fixes. The uncommitted 2026-11-29 work below was preserved. Six confirmed defects were fixed (see [CHALLENGES C17](CHALLENGES.md)); docs were synchronized and an English [interview guide](INTERVIEW-GUIDE.md) was added. 60 Python tests, venv `pip check`, ten Rust tests, strict Clippy, rustfmt and the frontend build passed, and a real source worker check passed offline with a cached model. The native app, installer and microphone were not exercised for this audit, so the 2026-11-29 next steps and physical gates below remain the resume point. No commit or push was made.

## Current continuation status - 2026-11-29

Resumed from the existing uncommitted language, worker-validation, cancellation, UI and dependency changes. Preserved that work and the Python CLI. The active `.venv` is now Python 3.12.16, populated offline from the previously prepared 41-package environment; the old Python 3.10 environment is preserved under ignored artifacts. No weights were downloaded and no microphone was activated. Fifty-five Python tests, venv `pip check`, nine Rust tests, strict all-target Clippy, Rust formatting and frontend production build passed. The installed CLI also worked outside the checkout.

Missing [BENCHMARKS](BENCHMARKS.md) and [SECURITY](SECURITY.md) were added, and README/architecture/dependency decisions synchronized. The browser fixture passed four languages, draft/save behavior, responsive widths and reduced motion using built assets. Its development-page navigation timed out with no confirmed cause. Native bridge mocking is separate from native runtime verification.

The Python 3.12 frozen worker rebuilt successfully. Real source/frozen checks loaded cached small offline, completed Hindi/Hinglish-mode VAD commands on one public Hindi fixture, preserved verbatim output and refused unauthorized downloads. No hypotheses were saved. The current worker inventory identified package-level notice gaps for CTranslate2 4.9.1 and tokenizers 0.23.3; pinned supplementary texts and installer checks were updated. Complete native/transitive redistribution review remains open.

Same-clip small/VAD Hindi comparison finished: no-prompt WER/CER 55.22%/23.65%, fixed Devanagari prompt 55.60%/22.53%. This mixed result does not establish a clear improvement. English/Hinglish comparisons are in progress; do not infer their completion from fixture availability. Current benchmark timings overlap build load and are not isolated performance measurements.

The release executable rebuilt. Updated NSIS packaging is in progress; installer existence alone is not success. Next: collect its exit status, run the isolated installer/offline-worker/uninstall check, inspect the actual native app without recording and finish the remaining corpus comparisons. No fresh remote CI, signed/public release or clean consumer-machine pass is claimed. New generated files remain ignored; no commit or push was made.

The old cancellation observer has obsolete pre-SONIQ names and UI text. An updated ignored observer is prepared but not armed. The owner was offered a guided check; no readiness answer or completed new microphone check has been observed. Do not start capture automatically or reuse historical PIDs. Remaining physical gates are inference-time cancellation, recording-time shutdown, shortcut-to-target insertion, fallback/reconnect capture and broader microphone/Hinglish quality. Optional LLM/fine-tuning still lack justified evidence.

## SONIQ interface and LinkedIn materials - 2026-11-27

The owner requested LinkedIn post/Projects/Featured content with media and an interface inspired by a supplied pearl-and-blue dashboard. The existing desktop now has glass cards, a dimensional microphone button, a setup panel, state-driven recording/processing animations and reduced-motion support. The Python CLI, capture and inference implementation are unchanged; no dependencies were added. LinkedIn drafts were prepared, then deleted at the owner's request. The connected LinkedIn tool supports people search only; nothing has been posted or added to the profile.

TypeScript/Vite production build, 47 Python tests and venv pip check passed. Browser layout checks at 1440, 1100, 900, 760 and 390 pixels passed without horizontal overflow or page errors; browser microphone controls remained disabled without the native bridge, and reduced-motion suppression passed. The native release executable was rebuilt successfully without bundling a new installer. It reached ready/off with an empty transcript, loaded five Preferences selectors and the saved shortcut, navigated back to Dictation, and passed reduced-motion/no-horizontal-overflow checks with no observed page errors. Plain CSS formatting was followed by another frontend build; production asset names and SHA-256 hashes remained identical to the assets used by that native build.

Actual native UI screenshots are `artifacts/linkedin/soniq-desktop.png` and `soniq-preferences.png` (terminology textarea masked). A 1600 × 1600 promotional cover, `soniq-linkedin-cover.png`, uses the real empty-transcript native screenshot in a decorative perspective frame and is labeled as an in-development UI preview. Media is ignored by Git. No microphone capture, model download, speech-quality experiment, installer verification or LinkedIn mutation was performed for this redesign. Historical hardware, model-quality and installer evidence below remains separate; this visual change does not close the remaining acceptance gates.

The inspected idle/empty app closed normally and was reopened without the temporary remote-debugging port. Native UI Automation confirmed ready/off, registered Ctrl+Space, preserved shortcut/microphone preference and visible automatic-input help. The absent preferred input remained visibly marked for fallback; physical capture was not tested. Dictation was restored, and the app was left open with its microphone off. Temporary preview/inspection listeners were closed. Final Python tests and venv pip check passed again; `git diff --check` passed. No commit or push was made.

## SONIQ rename - 2026-11-26

The active local workspace directory could not be renamed: Windows returned that another process was using it. The attempted directory rename made no filesystem change; no process was forcibly closed and no compatibility junction was created. GitHub and current project/component names were renamed independently. The local directory-path rename remains dependent on releasing that workspace lock.

The owner requested a complete project/repository rebrand to SONIQ and explicitly authorized discarding the open preview and restarting. GitHub repository identity/history were preserved while its name and local origin changed to `MuditTandon20/SONIQ`. Current app/window names, application identifier, mutex, Rust/npm/Python packages, CLI, worker, installer, tests, scripts, copyright label and repository links now use SONIQ/soniq. The Python package is `soniq/`; `python -m soniq` and the installed `soniq` command retain the existing subcommands/options. No recognition or capture behavior was changed.

The saved preferences were copied atomically into the new application settings directory, retaining shortcut, preferred microphone, model, language and other options; only the obsolete product-name vocabulary hint was updated. No audio or transcript data was copied. The owner-approved previous app closed normally. The renamed source passed 47 Python tests, venv pip check, nine Rust tests, strict Clippy and frontend build; the Python CLI was also exercised from outside the checkout. Full `npm run package` rebuilt the renamed frozen worker and SONIQ NSIS installer successfully. The rename was committed and pushed as `63bc795`; SONIQ installer installation, resource hashes, offline worker operation without external Python and uninstall passed. A separate real frozen-worker check loaded cached base offline and transcribed an existing licensed fixture with VAD and verbatim output, without saving the hypothesis. The live SONIQ app reached ready/off with Ctrl+Space registered and the saved microphone preference intact. No microphone was activated.

Historical verification entries below refer to their recorded commits and hashes. Old component labels are generalized or updated for navigation; those entries do not establish results for the newly renamed installer or vocabulary term.

## Previous continuation status - 2026-11-25

Latest requested change: automatic fallback from an absent saved headset to the Windows input, restoration of that preference on the next recording after reconnect, visible input names, refreshed Preferences metadata and Ctrl+Space as the two-key default are implemented. The owner's active shortcut was updated with other preferences preserved. Nine Rust tests, strict Clippy, 47 Python tests, venv pip check and frontend build passed. Release bundling, isolated install/offline-worker/uninstall checks and live native startup passed. Ctrl+Space registered at startup and appeared in the live shortcut display and Preferences. The saved headset was actually unlisted in the live device metadata, and the new fallback explanation was visible; no capture was started to test its physical fallback. The app was left ready for the owner with its microphone off. No physical audio capture or unplug/replug test was activated by automation; those remain separate owner-guided checks.

Latest guided checkpoint: the rebuilt release was opened ready/off with automatic insertion OFF. The owner was asked to start/stop a non-private recording for transcription cancellation. The observer timed out without a completed guided check and is no longer armed. No microphone was started by automation. Rearm the observer before asking the owner to repeat; do not mark this check passed. The app PID remains in ignored `artifacts/app.pid` and must be revalidated.

- The owner authorized the remaining verification work, then requested automated checks before further guided microphone tests. Automated checks did not activate a microphone. Subsequent owner-guided capture checks are recorded separately.
- Production-source Windows CI and strict Clippy passed at commit `8fc5e10` and again at `61ce119`; the fresh hosted Windows installer workflow passed at `8fc5e10` after the cleanup-check correction. The rebuilt local installer passed offline-worker/resource checks. Installed native startup and idle lifecycle checks passed. A workspace-path uninstall failed once, succeeded on retry, and the same native lifecycle/uninstall sequence passed from TEMP outside OneDrive. The intermittent workspace case remains undiagnosed.
- Native insertion fixtures exposed real Notepad/browser text corruption despite successful input-delivery counts. The source now uses verified synchronous Unicode RichEdit messages for modern Notepad and paced per-character Unicode input elsewhere, with field/session revalidation. The final fixed-text checks passed in Edge and Notepad, including 25-, 133- and 780-character cases, Hindi/accent/emoji text, password/read-only refusal, focus-change refusal and interruption of native insertion. These do not replace a real shortcut/microphone/ASR-to-target acceptance check.
- Six Rust tests, strict all-target Clippy and formatting passed; 47 Python tests, venv `pip check`, frontend build and npm runtime audit passed. No application dependency was added.
- Automatic insertion was restored OFF through the real Preferences flow, preserving other preferences. Automated test apps and the dev watcher were closed; the rebuilt release was then prepared for owner-guided checks with its microphone off. Do not assume historical PIDs or open test windows are current.
- A subsequent native development launch with forced Vite dependency reoptimization reached ready without any reload, 24.18 seconds after app process start. Normal close returned exit 0 with no app/worker left. The earlier blank initial navigation has no confirmed root cause; this one passing launch is not a broad startup guarantee.
- An exact-file worker inventory found a missing CTranslate2 license text; the matcher was corrected to recognize tqdm's existing British-spelled LICENCE; pinned upstream copies and MPL text are now mapped into installer notices. Full FFmpeg/native corresponding-source and redistribution review remains open. No signing certificate was found in current-user or local-machine stores. No public binary release is justified yet.

A licensed, pinned 20-clip Hindi pilot completed with tiny/base/small, including a real frozen-worker small/VAD run. Error rates remained high (small/VAD WER about 57.5%); this is not Hindi acceptance. Small weights were fetched only through an explicit CLI `--download` flag; no preferences, application dependencies, LLM or fine-tuning were added. See CHALLENGES for exact configurations and limitations. Resume from the latest evidence below. Remaining owner-guided gates are inference-time cancellation, recording-in-progress shutdown, physical shortcut-to-target insertion and broader microphone/Hinglish quality. A hosted CI runner does not establish clean consumer-machine or physical hardware acceptance.

## Repository publication - 2026-11-25

The owner authorized a public source repository at https://github.com/MuditTandon20/SONIQ. Existing local history and the saved desktop lifecycle fixes are being published; generated installers, recordings, reports and model weights remain excluded. Pre-publication checks passed: 47 Python tests, venv `pip check`, four Rust tests and Rust formatting. Remote CI and a packaged public release still require separate evidence. The implementation continuation and remaining interactive checks below remain the resume point.

1. **Speech foundation:** CLI, WAV, offline ASR, reference evaluation and model reuse are implemented and tested. Physical microphone verification remains separate.
2. **Desktop:** Tauri/React, CPAL capture, shortcuts, worker supervision, preview, cancellation, atomic preferences and guarded insertion/manual copy are implemented. Local build/installation, native readiness, idle lifecycle and owner-guided speech start/stop have observed evidence. Remaining interactive and target-app checks are separate gates.
3. **Correction:** original recovery, optional whitespace/filler/paragraph cleanup and terminology hints are implemented. No LLM without measured improvement.
4. **Streaming investigation:** optional bounded rolling preview and Silero VAD are implemented; real chunk comparisons ran. True incremental decoding and stable cumulative partials are not claimed.
5. **Research:** same-clip model/chunk/VAD experiments, WER/CER, latency and process peak memory measurements ran. Broader licensed multilingual data and justified fine-tuning remain future work.
6. **Release:** packaging scripts, supervision, single-instance protection, cleanup and Windows CI are implemented. Development-machine installer/lifecycle smoke checks passed. Clean-machine testing, signing and publication need separate evidence.

The owner subsequently authorized the remaining milestones together. Desktop, cleanup, bounded preview, experiments and packaging are now being delivered. Code availability is separate from acceptance evidence; see CHALLENGES for actual results.

Remaining gates: native capture cancellation and recording-in-progress shutdown; shortcut and Notepad/browser insertion with focus/password refusal; broader consented Hindi/Hinglish evaluation; actual clean-machine installer, signing and public release checks. Recognition evidence is limited to the observed short clips and still requires review. No LLM or fine-tuning is justified without measured benefit and suitable data. Rolling preview does not claim incremental decoding, stabilized cumulative text or automatic endpointing.

## Resume checkpoint — 2026-11-20

The owner asked to save everything and pause until they say “continue”. Continue from here; do not rebuild the project from scratch.

Completed and verified:

- Python suite: 47 passed. `pip check` passed.
- Rust suite: 4 passed after the latest startup/shortcut conflict changes. Strict `cargo clippy --locked --manifest-path src-tauri/Cargo.toml -- -D warnings` passed.
- TypeScript and Vite production build passed; npm runtime audit reported zero known vulnerabilities.
- Real source and PyInstaller-frozen workers performed offline tiny-model transcription with VAD; terminology hints were also checked in the frozen worker.
- Actual CPU chunk/VAD and twenty-pass latency experiments are recorded in CHALLENGES. Raw data is in ignored reports/.
- Production Rust executable built successfully: the then-current release executable, 9,034,752 bytes at this checkpoint. Its worker resource folder exists at `src-tauri/target/release/worker`.
- Cargo.lock and package-lock.json are ready to commit with the source. All dependency downloads/caches are already available locally.

Exact stopping point and next work:

1. **Installer bundling returned failure.** Tauri compiled the production executable, downloaded/hash-verified NSIS tools and ran makensis, but ended with Windows error 32: file in use. We launched the production app while bundling was still running; this is the likely file-lock cause, not yet confirmed by a successful retry. An installer file exists at the then-current NSIS installer (73,708,628 bytes), but **do not call it a verified successful installer** until a closed-app retry succeeds.
2. Close SONIQ before rebuilding. The app and Vite server were stopped for the pause. Run `npm run tauri -- build --config src-tauri/tauri.release.conf.json`. Existing packaged worker is current, so no PyInstaller rebuild is needed unless Python changes. Full repeatable packaging is `npm run package`.
3. Review adding the application license and `docs/THIRD_PARTY_NOTICES.md` to installer resources. The notices file exists but is not yet included in the release resource mapping. Actual FFmpeg DLL checked: 8.1.1, LGPL v3-or-later, GPL flag disabled. No complete public redistribution/license audit is claimed.
4. Verify actual desktop startup and local model readiness. The production app was launched once, but UI Automation inspection only saw WebView panes initially and returned no useful readiness evidence afterward. **No full native UI flow is verified yet.** A screenshot-only Edge check verified layout and the expected missing-desktop-bridge state; it did not exercise Rust IPC.
5. Test native microphone start/stop/cancel and shortcut behavior explicitly, then supported Notepad/browser fields, focus-change refusal and password-field refusal. No microphone was activated, and none of those application-specific acceptance checks has passed yet.
6. Verify installer install/uninstall in an isolated location, worker shutdown and crash cleanup. Builds are unsigned. No GitHub remote is configured; no remote CI run or public GitHub release occurred.

Development commands:

```powershell
Set-Location .
.\.venv\Scripts\python.exe -m pytest -q
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run desktop
# Close the running desktop app before packaging:
npm run tauri -- build --config src-tauri/tauri.release.conf.json
```

Temporary build investigation scripts/logs and screenshot are ignored under artifacts/. A temporary official sparse-index recovery script was needed for stalled registry freshness/DNS; normal locked downloads then worked. This helper is not an application dependency. Old generated `src-tauri/resources/worker` and `worker-build` folders can be cleaned after checking absolute paths; current source runtime output is `src-tauri/resources/soniq-worker`.

## Previous continuation status - 2026-11-20 (historical)

The checkpoint above is historical. Work resumed when the owner said "continue".

- Closed-app release bundling succeeded, exit 0, producing a 70.29 MiB installer. License and third-party notices are now mapped into release resources.
- Silent per-user installation into ignored `artifacts/install-smoke` passed, including resource presence and notice/license hash checks. Silent uninstall passed and removed that directory and the uninstall registry entry. This was the development machine, not a clean-machine test.
- Installed native inspection exposed two actual defects: the first snapshot could run before `Shared` registration, leaving preferences unloaded and a persistent error; closing the main window left the hidden indicator and frozen worker alive.
- Source now registers runtime state before explicitly creating configured windows, and requests full application exit when the main window closes. Four Rust tests, strict Clippy, formatting, 47 Python tests and venv `pip check` pass after the fixes.
- The updated native debug build with embedded production assets and the frozen worker reaches `Ready. Your microphone is off.`, shows model `base`, enables recording and has no connection error. Normal close was also verified with a source worker. A forced termination of the earlier installed desktop killed its frozen worker. Startup removed a deliberately created stale session directory and preserved a non-session marker directory.
- Development-server launches showed a blank WebView despite localhost HTTP 200. The cause is not diagnosed. Embedded-assets startup works; do not claim that `npm run desktop` has a verified usable native UI yet.
- Cleanup of the non-session `installer-smoke-preserve` test-marker directory under app-local captures was rejected by automatic approval review as "blocked by policy". It remains; it contains a non-audio test marker, not a recording. Do not treat this as a microphone cleanup failure.
- Owner-guided microphone tests confirmed start/stop and recording-indicator appearance/disappearance, but the first automatic-language/default-input and subsequent English-only transcripts were inaccurate. The intended input was the Nirvana headset; Windows default was the Realtek array. Explicit headset selection alone did not resolve recognition. See C8 in CHALLENGES for the subsequent same-recording diagnostics and limited evidence for terminology hints.
- Final release bundling passed with the lifecycle fixes: installer 73,707,746 bytes, SHA-256 `7D96533F3C569269E3679070F315FED017F6C9146757AA105A15DAB361853933`; release executable 9,036,288 bytes. Installed native readiness, initial snapshot/preferences, single-instance protection, normal close/frozen-worker exit, forced idle desktop termination/frozen-worker exit, and uninstall/preferences preservation all passed on this development machine. The isolated installation has been removed.
- The current release executable is open (PID in `artifacts/app.pid`) using English/base/INT8/Nirvana headset/verbatim, VAD enabled and vocabulary for the personal name and then-current product name. No model download or LLM was added. A guided native test recognized both names and the remainder of the requested sentence; its leading word was absent. The cause of that omission is not established. Completion left zero capture directories. Do not claim broad accuracy, capture-start timing diagnosis or 100% recognition.

Next steps:

1. The owner-guided native cancellation check passed: cancelled status, microphone off, enabled Start, disabled Copy, empty preview and zero capture directories. Inference-time cancellation and recording-in-progress shutdown still need separate evidence. Same-recording recognition comparisons remain limited to the observed clips; no broad accuracy claim is justified.
2. Target-app checks are now in progress. **Automatic insertion is temporarily ON** via the real Preferences/Save flow and must be restored OFF after testing. A dedicated empty the dedicated ignored insertion-test document is open in Notepad. The pending owner prompt asks for hold Ctrl+Alt+Space, wait for timer, dictate the supplied non-private phrase, release all modifiers and keep Notepad focused through insertion. Collect the result, then test browser insertion and focus/password refusal. Use ignored `artifacts/set-auto-insert.ps1 -Mode off` for the actual UI restore. Do not start recording automatically. Keep broad Hindi/Hinglish quality, LLM processing and fine-tuning gates separate.
3. The installer rebuild and lifecycle smoke checks are complete for the current source; do not redo them unless source/resource changes justify another build. No worker rebuild was needed because Python application source is unchanged. Only idle worker shutdown/crash checks passed; recording-in-progress shutdown still needs separate evidence.
4. Local checks are in ignored `artifacts/install-check.ps1`, `native-release-check.ps1`, `inspect-native.ps1`, `native-status.ps1`, `read-native-result.ps1` and `uninstall-check.ps1`. UI inspection returns transient output and must not persist transcripts. The diagnostic now explicitly imports the checkout because an older non-editable package copy exists in the venv; see C9. Its attempted no-dependency editable relink failed before installation because local build tooling lacked `bdist_wheel`; runtime dependency checks still pass.
5. Diagnose development WebView navigation separately. Clean-machine validation, exact-build redistribution audit, signing, remote CI and public publication remain unverified.
