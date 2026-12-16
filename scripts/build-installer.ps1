<#
.SYNOPSIS
    Builds dist\PaperEngine-Setup.exe.

.DESCRIPTION
    1. Builds the UI (paperengine.exe) and the engine (paperengine-engine.exe)
       in release mode.
    2. Builds the installer crate, which embeds both executables from
       PE_PAYLOAD_DIR at compile time.
    3. Copies the installer to dist\PaperEngine-Setup.exe.

    Honours CARGO_TARGET_DIR. Run from anywhere: paths are taken relative to
    the repository root.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

# A simple function (no param block), so flags like -p reach cargo untouched
# instead of being matched against PowerShell's common parameters.
function Invoke-Cargo {
    $CargoArgs = [string[]]$args
    Write-Host "> cargo $($CargoArgs -join ' ')" -ForegroundColor DarkGray
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo $($CargoArgs -join ' ') failed with exit code $LASTEXITCODE" }
}

Push-Location $root
$saved = @{ PE_PAYLOAD_DIR = $env:PE_PAYLOAD_DIR; PE_REQUIRE_PAYLOAD = $env:PE_REQUIRE_PAYLOAD }
try {
    Invoke-Cargo build --release -p paperengine -p paperengine-engine

    $target = if ($env:CARGO_TARGET_DIR) {
        if ([IO.Path]::IsPathRooted($env:CARGO_TARGET_DIR)) { $env:CARGO_TARGET_DIR } else { Join-Path $root $env:CARGO_TARGET_DIR }
    } else {
        Join-Path $root 'target'
    }
    $release = Join-Path $target 'release'
    foreach ($exe in 'paperengine.exe', 'paperengine-engine.exe') {
        if (-not (Test-Path (Join-Path $release $exe))) { throw "$exe was not built in $release" }
    }

    # The installer's build script packs these two files; without them it fails.
    $env:PE_PAYLOAD_DIR = $release
    $env:PE_REQUIRE_PAYLOAD = '1'
    Invoke-Cargo build --release -p paperengine-installer

    $setup = Join-Path $release 'PaperEngine-Setup.exe'
    if (-not (Test-Path $setup)) { throw "installer not found at $setup" }

    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force $dist | Out-Null
    $out = Join-Path $dist 'PaperEngine-Setup.exe'
    Copy-Item $setup $out -Force

    $size = (Get-Item $out).Length / 1MB
    $hash = (Get-FileHash $out -Algorithm SHA256).Hash
    Write-Host ("Built {0} ({1:N1} MB)" -f $out, $size) -ForegroundColor Green
    Write-Host "SHA256 $hash"
}
finally {
    foreach ($k in $saved.Keys) {
        if ($null -eq $saved[$k]) { Remove-Item "env:$k" -ErrorAction SilentlyContinue } else { Set-Item "env:$k" $saved[$k] }
    }
    Pop-Location
}
