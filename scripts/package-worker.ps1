$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $projectRoot
$pythonPath = Join-Path $projectRoot '.venv\Scripts\python.exe'
if (-not (Test-Path -LiteralPath $pythonPath)) { throw 'Create .venv and install requirements.lock first. See README.' }
& $pythonPath -m PyInstaller --noconfirm --clean --onedir --name soniq-worker --distpath src-tauri/resources --workpath build/pyinstaller --specpath build --collect-all faster_whisper --collect-all ctranslate2 --collect-all tokenizers --exclude-module av --collect-all onnxruntime --collect-all huggingface_hub scripts/worker_entry.py
if ($LASTEXITCODE -ne 0) { throw 'Worker packaging failed.' }
# CTranslate2's wheel brings NVIDIA's cuDNN loader. SONIQ runs on the processor only and never needs it.
Remove-Item -LiteralPath src-tauri/resources/soniq-worker/_internal/ctranslate2/cudnn64_9.dll -ErrorAction SilentlyContinue
if (Get-ChildItem src-tauri/resources/soniq-worker -Recurse -File | Where-Object { $_.Name -match '^(av|sw)(codec|format|util|filter|device|resample|scale)|x26[45]|^(cudnn|cublas|nvcuda)' }) { throw 'The package contains FFmpeg, x264/x265 or NVIDIA files.' }
# docs/licenses holds Intel's terms for exactly this file. Fetch the matching texts before changing the hash.
# .NET computes it because Get-FileHash is missing when PowerShell 7 starts this script through npm.
$openmp = Join-Path $projectRoot 'src-tauri/resources/soniq-worker/_internal/ctranslate2/libiomp5md.dll'
$hash = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($openmp))).Replace('-', '')
if ($hash -ne '982233366b0afcda1e0f55a0b134097e35b779613f54ddb69e685e6cd06b755f') { throw 'libiomp5md.dll changed. Check its licence texts in docs/licenses first.' }
Write-Output "Packaged speech engine: $projectRoot\src-tauri\resources\soniq-worker"
exit 0
