<#
.SYNOPSIS
    EntengRS verification gates (Windows PowerShell).

.DESCRIPTION
    Runs the automated gates from docs/REVIEW_CHECKLIST.md section 0:
    UI typecheck + build, cargo fmt --check, clippy -D warnings, cargo test.

.PARAMETER Quick
    Fast pre-commit subset: UI typecheck + cargo fmt --check only.

.PARAMETER Release
    Also run `cargo build --release` (slow, release-affecting changes only).

.PARAMETER SkipUi
    Skip UI gates (when ui/node_modules is not installed).

.EXAMPLE
    pwsh -File scripts/gates.ps1
    pwsh -File scripts/gates.ps1 -Quick
    pwsh -File scripts/gates.ps1 -Release
#>
param(
    [switch]$Quick,
    [switch]$Release,
    [switch]$SkipUi
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    function Invoke-Step {
        param([string]$Name, [scriptblock]$Command)
        Write-Host ""
        Write-Host "==> $Name" -ForegroundColor Cyan
        & $Command
        if ($LASTEXITCODE -ne 0) {
            throw "Gate failed: $Name (exit code $LASTEXITCODE)"
        }
    }

    if (-not $SkipUi) {
        if (-not (Test-Path (Join-Path $Root "ui/node_modules"))) {
            throw "ui/node_modules missing. Run: npm --prefix ui ci"
        }
        Invoke-Step "UI typecheck" { npm --prefix ui run typecheck }
    }

    Invoke-Step "cargo fmt --check" { cargo fmt --check }

    if ($Quick) {
        Write-Host ""
        Write-Host "Quick gates passed." -ForegroundColor Green
        return
    }

    if (-not $SkipUi) {
        # ui/dist must exist before any cargo build because tauri::generate_context! embeds it.
        # Removing the old dist first avoids Vite's prepareOutDir rmSync hitting sandbox shims.
        $DistDir = Join-Path $Root "ui/dist"
        if (Test-Path $DistDir) {
            Remove-Item -Recurse -Force $DistDir
        }
        Invoke-Step "UI build" { npm --prefix ui run build }
    }

    Invoke-Step "cargo clippy --all-targets -- -D warnings" {
        cargo clippy --all-targets -- -D warnings
    }
    Invoke-Step "cargo test" { cargo test }

    if ($Release) {
        Invoke-Step "cargo build --release" { cargo build --release }
    }

    Write-Host ""
    Write-Host "All gates passed." -ForegroundColor Green
}
finally {
    Pop-Location
}
