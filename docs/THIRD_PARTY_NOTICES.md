# Third-party components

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
| `MPL-2.0.txt`, `CTranslate2-*`, `tokenizers-*`, `tqdm-*` | Texts missing from those packages, taken from their upstream sources below |

- **Intel.** `libiomp5md.dll` in the CTranslate2 4.9.1 wheel has the same size and CRC-32 checksum as the one in Intel's own `intel-openmp` 2025.3.0 package on PyPI, so that package's texts are used. CTranslate2 builds with the oneAPI Base Toolkit 2025.3.0, so the oneMKL text comes from Intel's `mkl` 2025.3.0 package. Packaging fails if `libiomp5md.dll` changes.
- **NVIDIA.** The published `ctranslate2.dll` is built with CUDA Toolkit 12.8 support. SONIQ ships that file unchanged, runs only on the processor and includes no separate NVIDIA library. [NVIDIA's CUDA EULA](https://docs.nvidia.com/cuda/eula/index.html) applies to NVIDIA's parts.
- **MPL 2.0.** Five Rust crates and tqdm are used unchanged. `Rust-crates.txt` and `Python-packages.txt` link to their source.
- **Microsoft.** The Visual C++ runtime files come with Python and its packages under Microsoft's redistribution terms.

Run `python scripts/collect-licenses.py` after a dependency change; it rewrites the Rust, JavaScript and Python lists from the installed packages. This inventory was made with care by the developer. It is not a review by a lawyer.

## Upstream texts

| File | Source |
| --- | --- |
| `CTranslate2-4.9.1-LICENSE.txt` | https://github.com/OpenNMT/CTranslate2/blob/v4.9.1/LICENSE |
| `tokenizers-0.23.3-LICENSE.txt` | https://github.com/huggingface/tokenizers/blob/v0.23.3/LICENSE |
| `tqdm-4.70.1-LICENCE.txt` | https://github.com/tqdm/tqdm/blob/v4.70.1/LICENCE |
| `MPL-2.0.txt` | https://www.mozilla.org/media/MPL/2.0/index.txt |

## FFmpeg

The packaged application contains no PyAV, FFmpeg, x264, x265 or NVIDIA cuDNN, and packaging fails if such a file appears. Only a source installation with pip downloads PyAV, whose Windows wheel brings those libraries under their own LGPL and GPL terms.

## Speech models

Models are downloaded separately and are not part of the application.

| Models | Origin | Files used | License |
| --- | --- | --- | --- |
| `tiny`, `base`, `small` | OpenAI Whisper | Systran's faster-whisper conversions | MIT |
| `hinglish-swift` | Oriserve, from whisper-base | `MSpider3/whisper-hindi2hinglish-swift-ct2` | Apache-2.0 |
| `hinglish-apex` | Oriserve, from whisper-large-v3-turbo | `abhayhadez/anchor-hinglish-apex-ct2` | Apache-2.0 |
| `hinglish-prime` | Oriserve, from whisper-large-v3 | `itsskofficial/livewhisper-hinglish-prime` | Apache-2.0 |

Credit for the three Hinglish models belongs to Oriserve. Check each model card before redistributing weights.
