#Requires -Version 5.1
<#
.SYNOPSIS
    Build single-file native Win32 installer dist\VietRustIME-Setup.exe.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot
try {
    . (Join-Path $PSScriptRoot 'env.ps1')

    Write-Output '==> Building release payloads (viet-tsf, viet-tray)...'
    cargo build --release -p viet-tsf -p viet-tray
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to build payloads (exit $LASTEXITCODE)."
    }

    Write-Output '==> Building standalone single-file installer (viet-setup)...'
    cargo build --release -p viet-setup
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to build viet-setup (exit $LASTEXITCODE)."
    }

    $distDir = Join-Path $repoRoot 'dist'
    New-Item -ItemType Directory -Path $distDir -Force | Out-Null

    $srcExe = Join-Path $repoRoot 'target\release\viet-setup.exe'
    $dstExe = Join-Path $distDir 'VNKR-Setup.exe'
    Copy-Item -LiteralPath $srcExe -Destination $dstExe -Force
    $legacyExe = Join-Path $distDir 'VietRustIME-Setup.exe'
    if (Test-Path -LiteralPath $legacyExe) {
        Remove-Item -LiteralPath $legacyExe -Force -ErrorAction SilentlyContinue
    }

    $item = Get-Item -LiteralPath $dstExe
    $mb = [Math]::Round($item.Length / 1MB, 2)
    $hash = (Get-FileHash -LiteralPath $dstExe -Algorithm SHA256).Hash

    $imports = objdump -p $dstExe | Select-String -Pattern 'DLL Name:' | ForEach-Object { $_.Line.Trim() }
    $badImports = $imports | Where-Object { $_ -match 'libgcc|libwinpthread|libstdc\+\+' }
    if ($badImports) {
        throw "Forbidden MinGW runtime DLL import(s) found: $($badImports -join ', ')"
    }

    Write-Output '=== INSTALLER READY ==='
    Write-Output "Path:   $dstExe"
    Write-Output "Size:   $($item.Length) bytes ($mb MB)"
    Write-Output "SHA256: $hash"
    Write-Output 'Imports:'
    $imports | ForEach-Object { Write-Output "  $_" }
} finally {
    Pop-Location
}
