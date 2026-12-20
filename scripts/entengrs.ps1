# EntengRS CLI wrapper untuk PowerShell.
# Otomatis meminta hak Administrator (UAC) bila sesi saat ini belum elevated.
# Contoh:
#   .\scripts\entengrs.ps1 scan
#   .\scripts\entengrs.ps1 tweaks preset balanced --yes
#   .\scripts\entengrs.ps1 repair integrity sfc
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cli = Join-Path $root "target\release\enteng-cli.exe"
if (-not (Test-Path $cli)) {
    Write-Error "enteng-cli.exe belum dibangun. Jalankan dari root proyek: npm --prefix ui run build; cargo build --release"
    exit 1
}
& $cli --elevate @args
exit $LASTEXITCODE
