# Third-party components and redistribution

## SONIQ 0.3.0 for Windows - 2026-12-27

SONIQ's own code is MIT licensed. The parts below are not: each keeps its own licence. Their texts are installed with SONIQ in the folder `licenses` and kept in `docs/licenses` in the source.

| Texts | What they cover |
| --- | --- |
| `INSTALLER-TERMS.txt` | The terms the installer shows before it installs |
| `Intel-OpenMP-2025.3.0-LICENSE.txt`, `Intel-OpenMP-2025.3.0-third-party-programs.txt` | `libiomp5md.dll`, the Intel OpenMP Runtime Library, under Intel's End User License Agreement for Developer Tools (August 2024) |
| `Intel-oneMKL-2025.3.0-LICENSE.txt` | The parts of the Intel oneAPI Math Kernel Library inside `ctranslate2.dll`, under the Intel Simplified Software License (October 2022) |
| `Native-libraries.txt` | oneDNN, spdlog, cpu_features and other libraries built into packages that do not carry these texts themselves |
| `Rust-crates.txt` | The 249 crates compiled into `soniq.exe` |
| `JavaScript-packages.txt` | React and the Tauri interface library |
| `Python-packages.txt` | Python and the packages in the speech engine; it may name a few that are installed for the build but not copied |
| `MPL-2.0.txt`, `CTranslate2-*`, `tokenizers-*`, `tqdm-*` | Texts missing from those packages; see below |

- **Intel.** `libiomp5md.dll` in the CTranslate2 4.9.1 wheel has the same size and CRC-32 checksum as the one in Intel's own `intel-openmp` 2025.3.0 package on PyPI, so that package's texts are used. CTranslate2 builds with the oneAPI Base Toolkit 2025.3.0, so the oneMKL text comes from Intel's `mkl` 2025.3.0 package. Packaging fails if `libiomp5md.dll` changes.
- **NVIDIA.** The published `ctranslate2.dll` is built with CUDA Toolkit 12.8 support. SONIQ ships that file unchanged, runs only on the processor and includes no separate NVIDIA library. [NVIDIA's CUDA EULA](https://docs.nvidia.com/cuda/eula/index.html) applies to NVIDIA's parts.
- **MPL 2.0.** Five Rust crates and tqdm are used unchanged. `Rust-crates.txt` and `Python-packages.txt` link to their source.
- **Microsoft.** The Visual C++ runtime files come with Python and its packages under Microsoft's redistribution terms.

Run `python scripts/collect-licenses.py` after a dependency change; it rewrites the Rust, JavaScript and Python lists from the installed packages. This inventory was made with care by the developer. It is not a review by a lawyer.

## Earlier inventory - 2026-11-29

The Python 3.12 rebuild has 12 bundled distribution metadata directories and 138 executable/native/model files. The inventory found no license text in the checked package/metadata locations for CTranslate2 4.9.1 and tokenizers 0.23.3. Supplementary copies from their versioned upstream sources are included by the existing `docs/licenses/` resource mapping:

- [CTranslate2 4.9.1 upstream license](https://github.com/OpenNMT/CTranslate2/blob/v4.9.1/LICENSE), saved as `CTranslate2-4.9.1-LICENSE.txt`, SHA-256 `54aa79d9fe3c09e67a16dcd95b9e88676405a6ec174efda31036983cf7672ecb`.
- [tokenizers 0.23.3 upstream license](https://github.com/huggingface/tokenizers/blob/v0.23.3/LICENSE), saved as `tokenizers-0.23.3-LICENSE.txt`, SHA-256 `c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4`.

The historical 4.9.0 copy below remains as evidence for the earlier worker. These additional texts address the observed package-level gaps; exact native/transitive corresponding-source and notice review is still incomplete. The inventory report remains ignored at `reports/worker-inventory-20261129.json`.

SONIQ application source is MIT licensed. That does not relicense bundled third-party code, native libraries or model weights. Runtime package metadata and available license files are retained in the packaged worker's `_internal/*dist-info` directories.

Principal components: faster-whisper and CTranslate2 (MIT, with the Intel OpenMP runtime `libiomp5md.dll`), NumPy (BSD, with OpenBLAS), ONNX Runtime (MIT), Hugging Face Hub/tokenizers (Apache-2.0), Python (PSF), Tauri/React and their transitive dependencies. Refer to the actual versions and provided upstream license texts; this list is not a complete dependency-license audit.

From version 0.3.0 the packaged application contains no PyAV, FFmpeg, x264, x265 or NVIDIA cuDNN ([D24](DECISIONS.md)); packaging fails if such a file appears. Only a source installation with pip downloads PyAV, whose Windows wheel brings those libraries under their own LGPL and GPL terms. Version 0.2.0 did contain them and was never published.

- faster-whisper: https://github.com/SYSTRAN/faster-whisper
- CTranslate2: https://github.com/OpenNMT/CTranslate2
- ONNX Runtime: https://github.com/microsoft/onnxruntime

Do not label the entire installer “MIT only” or claim that packaging success establishes redistribution compliance. Signing and a check on other people's computers remain open.

Models are not bundled. The desktop permits multilingual tiny/base/small from faster-whisper's identified Systran Hugging Face repositories (MIT), and `hinglish-prime`: Oriserve/Whisper-Hindi2Hinglish-Prime (Apache-2.0, fine-tuned from openai/whisper-large-v3, MIT) in the CTranslate2 conversion `itsskofficial/livewhisper-hinglish-prime` at a pinned commit (Apache-2.0). `hinglish-swift` (fine-tuned from openai/whisper-base) and `hinglish-apex` (from openai/whisper-large-v3-turbo) are also Oriserve models under Apache-2.0, in the conversions `MSpider3/whisper-hindi2hinglish-swift-ct2` and `abhayhadez/anchor-hinglish-apex-ct2` at pinned commits. Credit for these three models belongs to Oriserve. Review each model card and upstream Whisper license before redistributing weights. Custom datasets require consent or suitable licenses; the local JFK evaluation audio is not included in this application package.

## Supplementary license evidence (2026-11-25)

The existing frozen worker inventory contains 13 distribution metadata directories and 137 executable/native/model files. This does not enumerate every dependency. ONNX Runtime's license and third-party notices are present inside its package directory; they must not be inferred missing solely from its dist-info directory. The CTranslate2 license text was absent from its checked package. The first inventory incorrectly missed tqdm's existing British-spelled `licenses/LICENCE`; the matcher now recognizes that spelling. The installer includes supplementary pinned upstream texts and a full MPL text under `licenses/`:

- `CTranslate2-4.9.0-LICENSE.txt`: https://github.com/OpenNMT/CTranslate2/blob/v4.9.0/LICENSE, SHA-256 `54aa79d9fe3c09e67a16dcd95b9e88676405a6ec174efda31036983cf7672ecb`.
- `tqdm-4.70.1-LICENCE.txt`: https://github.com/tqdm/tqdm/blob/v4.70.1/LICENCE, SHA-256 `fcff87c3a47ce8028a8512aa182d4fcf0ad1c90544ee75cf9b343684cac194de`.
- `MPL-2.0.txt`: https://www.mozilla.org/media/MPL/2.0/index.txt, SHA-256 `3f3d9e0024b1921b067d6f7f88deb4a60cbe7a78e76c64e3f1d7fc3b779b9d04`.

These versioned texts cover identified gaps in this build's notices. Refresh the inventory and verify applicability when changing dependencies. Remaining native/transitive obligations still require review before binary publication. No audit completion is claimed.

Run `python scripts/inventory-worker.py --worker src-tauri/resources/soniq-worker --output reports/worker-inventory.json` to create a new, non-overwriting local report. Reports are ignored by Git.
