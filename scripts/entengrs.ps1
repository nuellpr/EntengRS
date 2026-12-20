# EntengRS Launcher (gaya WinUtil) — buka aplikasi desktop langsung dari PowerShell/CMD.
#
# PowerShell (satu baris, otomatis minta UAC Administrator):
#   irm https://raw.githubusercontent.com/nuellpr/EntengRS/main/scripts/entengrs.ps1 | iex
#
# Atau dari salinan lokal repositori:
#   .\scripts\entengrs.ps1
#
# Urutan pencarian executable:
#   1. $env:ENTENGRS_EXE (bila diatur)
#   2. Build lokal: <repo>\target\release\enteng-rs.exe
#   3. Salinan terpasang: %LOCALAPPDATA%\EntengRS\bin\enteng-rs.exe
#   4. Unduh aset EntengRS-x64.exe dari GitHub Release terbaru
$ErrorActionPreference = "Stop"

$Repo = "nuellpr/EntengRS"
$RawUrl = "https://raw.githubusercontent.com/$Repo/main/scripts/entengrs.ps1"
$ApiLatest = "https://api.github.com/repos/$Repo/releases/latest"
$InstallDir = Join-Path $env:LOCALAPPDATA "EntengRS\bin"
$InstalledExe = Join-Path $InstallDir "enteng-rs.exe"
$AssetName = "EntengRS-x64.exe"

function Test-EntengAdmin {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Stop-EntengLauncher {
    param([string]$Message)
    if ($Message) {
        Write-Host $Message -ForegroundColor Red
    }
    Read-Host "Tekan Enter untuk keluar" | Out-Null
    exit 1
}

if (-not (Test-EntengAdmin)) {
    Write-Host "Meminta hak Administrator (UAC)..." -ForegroundColor Yellow
    try {
        if ($PSCommandPath) {
            $arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`""
        } else {
            $command = "`$ErrorActionPreference='Stop'; irm '$RawUrl' | iex"
            $arguments = "-NoProfile -ExecutionPolicy Bypass -Command `"$command`""
        }
        Start-Process powershell.exe -Verb RunAs -ArgumentList $arguments | Out-Null
    } catch {
        Stop-EntengLauncher "Elevasi dibatalkan atau gagal: $($_.Exception.Message)"
    }
    return
}

function Resolve-EntengExe {
    if ($env:ENTENGRS_EXE) {
        if (Test-Path -LiteralPath $env:ENTENGRS_EXE) {
            return $env:ENTENGRS_EXE
        }
    }
    if ($PSScriptRoot) {
        $localBuild = Join-Path (Split-Path -Parent $PSScriptRoot) "target\release\enteng-rs.exe"
        if (Test-Path -LiteralPath $localBuild) {
            return $localBuild
        }
    }
    $cwdBuild = Join-Path (Get-Location).Path "target\release\enteng-rs.exe"
    if (Test-Path -LiteralPath $cwdBuild) {
        return $cwdBuild
    }
    if (Test-Path -LiteralPath $InstalledExe) {
        return $InstalledExe
    }

    Write-Host "Mengunduh EntengRS versi terbaru dari GitHub..." -ForegroundColor Cyan
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers = @{ "User-Agent" = "EntengRS-Launcher" }
    $release = Invoke-RestMethod -Uri $ApiLatest -Headers $headers -UseBasicParsing
    $asset = $release.assets | Where-Object { $_.name -eq $AssetName } | Select-Object -First 1
    if (-not $asset) {
        $asset = $release.assets | Where-Object { $_.name -like "*.exe" } | Select-Object -First 1
    }
    if (-not $asset) {
        throw "Rilis terbaru di GitHub tidak memiliki aset executable (.exe)."
    }
    if (-not (Test-Path -LiteralPath $InstallDir)) {
        New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    }
    $tempFile = "$InstalledExe.download"
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $tempFile -UseBasicParsing
    $downloaded = Get-Item -LiteralPath $tempFile
    if ($downloaded.Length -lt 1MB) {
        Remove-Item -LiteralPath $tempFile -Force -ErrorAction SilentlyContinue
        throw "Berkas unduhan tidak valid (ukuran terlalu kecil)."
    }
    Move-Item -LiteralPath $tempFile -Destination $InstalledExe -Force
    return $InstalledExe
}

try {
    $exePath = Resolve-EntengExe
    Write-Host "Menjalankan EntengRS sebagai Administrator..." -ForegroundColor Green
    Start-Process -FilePath $exePath
} catch {
    Stop-EntengLauncher "Gagal menjalankan EntengRS: $($_.Exception.Message)"
}
