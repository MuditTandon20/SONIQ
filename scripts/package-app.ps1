$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $projectRoot
# Rust embeds source paths in panic messages. Replace the builder's own folders so
# a shared executable does not reveal the Windows account name.
$separator = [char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$env:USERPROFILE=~",
    "--remap-path-prefix=$projectRoot=soniq"
) -join $separator
npx tauri build --config src-tauri/tauri.release.conf.json
if ($LASTEXITCODE -ne 0) { throw 'Application packaging failed.' }
$executable = Join-Path $projectRoot 'src-tauri\target\release\soniq.exe'
$text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($executable))
if ($text.Contains($env:USERPROFILE)) { throw 'The executable still contains the builder''s profile path.' }
Write-Output 'Packaged application; no builder profile path found in the executable.'
