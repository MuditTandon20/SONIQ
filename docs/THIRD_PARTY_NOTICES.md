# Third-party components and redistribution

## Current worker inventory - 2026-11-29

The Python 3.12 rebuild has 12 bundled distribution metadata directories and 138 executable/native/model files. The inventory found no license text in the checked package/metadata locations for CTranslate2 4.9.1 and tokenizers 0.23.3. Supplementary copies from their versioned upstream sources are included by the existing `docs/licenses/` resource mapping:

- [CTranslate2 4.9.1 upstream license](https://github.com/OpenNMT/CTranslate2/blob/v4.9.1/LICENSE), saved as `CTranslate2-4.9.1-LICENSE.txt`, SHA-256 `54aa79d9fe3c09e67a16dcd95b9e88676405a6ec174efda31036983cf7672ecb`.
- [tokenizers 0.23.3 upstream license](https://github.com/huggingface/tokenizers/blob/v0.23.3/LICENSE), saved as `tokenizers-0.23.3-LICENSE.txt`, SHA-256 `c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4`.

The historical 4.9.0 copy below remains as evidence for the earlier worker. These additional texts address the observed package-level gaps; exact native/transitive corresponding-source and notice review is still incomplete. The inventory report remains ignored at `reports/worker-inventory-20261129.json`.

SONIQ application source is MIT licensed. That does not relicense bundled third-party code, native libraries or model weights. Runtime package metadata and available license files are retained in the packaged worker's `_internal/*dist-info` directories.

Principal components: faster-whisper and CTranslate2 (MIT), NumPy (BSD), PyAV (BSD source), ONNX Runtime (MIT), Hugging Face Hub/tokenizers (Apache-2.0), Python (PSF), Tauri/React and their transitive dependencies. Refer to the actual versions and provided upstream license texts; this list is not a complete dependency-license audit.

This software uses FFmpeg libraries through PyAV. The installed PyAV 17.1.0 wheel reports FFmpeg 8.1.1; its loaded avutil DLL reports **LGPL version 3 or later**, with `--enable-gpl` absent from its configuration. This was checked on the actual installed Windows wheel, rather than inferred from the PyAV project's source license or an unrelated wheel. Other wheels/builds may differ.

- FFmpeg project and redistribution guidance: https://ffmpeg.org/legal.html
- FFmpeg source releases: https://ffmpeg.org/releases/
- PyAV source and wheel build system: https://github.com/PyAV-Org/PyAV and https://github.com/PyAV-Org/pyav-ffmpeg
- faster-whisper: https://github.com/SYSTRAN/faster-whisper
- CTranslate2: https://github.com/OpenNMT/CTranslate2
- ONNX Runtime: https://github.com/microsoft/onnxruntime

Before a public binary release, complete the dependency inventory and corresponding-source/notice obligations for the exact bundled native builds and transitive libraries. Do not label the entire installer “MIT only” or claim that packaging success establishes redistribution compliance. Public distribution, signing and clean-machine verification remain release gates. No public release was published by this local build.

Models are not bundled. The desktop permits multilingual tiny/base/small from faster-whisper's identified Systran Hugging Face repositories (MIT), and `hinglish-prime`: Oriserve/Whisper-Hindi2Hinglish-Prime (Apache-2.0, fine-tuned from openai/whisper-large-v3, MIT) in the CTranslate2 conversion `itsskofficial/livewhisper-hinglish-prime` at a pinned commit (Apache-2.0). Credit for that model belongs to Oriserve. Review each model card and upstream Whisper license before redistributing weights. Custom datasets require consent or suitable licenses; the local JFK evaluation audio is not included in this application package.

## Supplementary license evidence (2026-11-25)

The existing frozen worker inventory contains 13 distribution metadata directories and 137 executable/native/model files. This does not enumerate every dependency. ONNX Runtime's license and third-party notices are present inside its package directory; they must not be inferred missing solely from its dist-info directory. The CTranslate2 license text was absent from its checked package. The first inventory incorrectly missed tqdm's existing British-spelled `licenses/LICENCE`; the matcher now recognizes that spelling. The installer includes supplementary pinned upstream texts and a full MPL text under `licenses/`:

- `CTranslate2-4.9.0-LICENSE.txt`: https://github.com/OpenNMT/CTranslate2/blob/v4.9.0/LICENSE, SHA-256 `54aa79d9fe3c09e67a16dcd95b9e88676405a6ec174efda31036983cf7672ecb`.
- `tqdm-4.70.1-LICENCE.txt`: https://github.com/tqdm/tqdm/blob/v4.70.1/LICENCE, SHA-256 `fcff87c3a47ce8028a8512aa182d4fcf0ad1c90544ee75cf9b343684cac194de`.
- `MPL-2.0.txt`: https://www.mozilla.org/media/MPL/2.0/index.txt, SHA-256 `3f3d9e0024b1921b067d6f7f88deb4a60cbe7a78e76c64e3f1d7fc3b779b9d04`.

These versioned texts cover identified gaps in this build's notices. Refresh the inventory and verify applicability when changing dependencies. Exact FFmpeg corresponding source/build settings and remaining native/transitive obligations still require review before binary publication. See https://ffmpeg.org/legal.html. No audit completion is claimed.

Run `python scripts/inventory-worker.py --worker src-tauri/resources/soniq-worker --output reports/worker-inventory.json` to create a new, non-overwriting local report. Reports are ignored by Git.
