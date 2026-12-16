#Requires -Version 5.1
<#
.SYNOPSIS
    Install and register VietRustIME (x64 Windows 11 TSF COM DLL + System Tray).
.DESCRIPTION
    Must be run from an elevated (Administrator) PowerShell prompt.
#>
[CmdletBinding()]
param(
    [switch]$NoLaunch
)

$ErrorActionPreference = 'Stop'

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdmin) {
    throw 'install.ps1 requires Administrator privileges (Run PowerShell as Administrator).'
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$releaseDir = Join-Path $repoRoot 'target\release'
$dllSrc = Join-Path $releaseDir 'viet_tsf.dll'
$traySrc = Join-Path $releaseDir 'viet-tray.exe'
$icoSrc = Join-Path $repoRoot 'assets\logo.ico'

foreach ($f in @($dllSrc, $traySrc, $icoSrc)) {
    if (-not (Test-Path -LiteralPath $f)) {
        throw "Missing required build artifact: $f. Run 'cargo build --workspace --release' first."
    }
}

$installDir = Join-Path $env:ProgramFiles 'VietRustIME'
$dllDst = Join-Path $installDir 'viet_tsf.dll'
$trayDst = Join-Path $installDir 'viet-tray.exe'
$icoDst = Join-Path $installDir 'logo.ico'

# Stop running tray if updating
Get-Process -Name 'viet-tray' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400

New-Item -ItemType Directory -Path $installDir -Force | Out-Null
Copy-Item -LiteralPath $dllSrc -Destination $dllDst -Force
Copy-Item -LiteralPath $traySrc -Destination $trayDst -Force
Copy-Item -LiteralPath $icoSrc -Destination $icoDst -Force

# Grant ALL APPLICATION PACKAGES (S-1-15-2-1) Read & Execute so Edge, Terminal, and UWP apps can load viet_tsf.dll
$icaclsOut = & icacls.exe $installDir /grant '*S-1-15-2-1:(OI)(CI)(RX)' /T 2>&1
if ($LASTEXITCODE -ne 0) {
    throw "icacls failed (exit $LASTEXITCODE): $icaclsOut"
}

# Register COM InProcServer32 & Windows 11 TSF Profile/Categories
$regProc = Start-Process -FilePath 'regsvr32.exe' -ArgumentList '/s', "`"$dllDst`"" -Wait -PassThru
if ($regProc.ExitCode -ne 0) {
    throw "regsvr32 registration failed with exit code $($regProc.ExitCode)."
}

$clsidKey = 'Registry::HKEY_LOCAL_MACHINE\SOFTWARE\Classes\CLSID\{9B4F2C1A-7E83-4D59-A6C1-3F2B8D90E101}\InProcServer32'
if (-not (Test-Path -LiteralPath $clsidKey)) {
    throw "Verification failed: COM CLSID key not found at $clsidKey"
}

Write-Output "VietRustIME installed and registered cleanly at: $installDir"
Write-Output "Registered CLSID: $clsidKey"

if (-not $NoLaunch) {
    Start-Process -FilePath $trayDst
    Write-Output "Launched viet-tray.exe"
}
