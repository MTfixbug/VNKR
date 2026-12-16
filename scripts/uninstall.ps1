#Requires -Version 5.1
<#
.SYNOPSIS
    Unregister and remove VNKR (and any legacy VietRustIME) cleanly from HKLM/HKCU/Program Files.
.DESCRIPTION
    Must be run from an elevated (Administrator) PowerShell prompt.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdmin) {
    throw 'uninstall.ps1 requires Administrator privileges (Run PowerShell as Administrator).'
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Win32PendingDelete {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool MoveFileExW(string lpExistingFileName, string lpNewFileName, uint dwFlags);
}
'@ -ErrorAction SilentlyContinue

Get-Process -Name 'vnkr-tray', 'viet-tray' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400

$targets = @(
    @{
        Name = 'VNKR'
        Clsid = '{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}'
        InstallDir = (Join-Path $env:ProgramFiles 'VNKR')
        DllFilter = 'vnkr_tsf*.dll'
        RunValue = 'VNKR'
        UninstallKey = 'Registry::HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VNKR'
    },
    @{
        Name = 'VietRustIME'
        Clsid = '{9B4F2C1A-7E83-4D59-A6C1-3F2B8D90E101}'
        InstallDir = (Join-Path $env:ProgramFiles 'VietRustIME')
        DllFilter = 'viet_tsf*.dll'
        RunValue = 'VietRustIME'
        UninstallKey = 'Registry::HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VietRustIME'
    }
)

$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

foreach ($t in $targets) {
    if (Test-Path -LiteralPath $t.InstallDir) {
        Get-ChildItem -LiteralPath $t.InstallDir -Filter $t.DllFilter -File -ErrorAction SilentlyContinue | ForEach-Object {
            $regProc = Start-Process -FilePath 'regsvr32.exe' -ArgumentList '/u', '/s', "`"$($_.FullName)`"" -Wait -PassThru
            if ($regProc.ExitCode -ne 0) {
                Write-Warning "regsvr32 /u $($_.Name) exited with $($regProc.ExitCode); continuing cleanup."
            }
        }
    }

    if (Test-Path -LiteralPath $runKey) {
        Remove-ItemProperty -Path $runKey -Name $t.RunValue -ErrorAction SilentlyContinue
    }

    foreach ($regPath in @(
        "Registry::HKEY_LOCAL_MACHINE\SOFTWARE\Classes\CLSID\$($t.Clsid)",
        "Registry::HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\CTF\TIP\$($t.Clsid)",
        $t.UninstallKey
    )) {
        if (Test-Path -LiteralPath $regPath) {
            Remove-Item -LiteralPath $regPath -Recurse -Force -ErrorAction SilentlyContinue
        }
    }

    if (Test-Path -LiteralPath $t.InstallDir) {
        try {
            Remove-Item -LiteralPath $t.InstallDir -Recurse -Force -ErrorAction Stop
            Write-Output "Removed $($t.InstallDir)"
        } catch {
            $stamp = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            Get-ChildItem -LiteralPath $t.InstallDir -Force -ErrorAction SilentlyContinue | ForEach-Object {
                $item = $_
                try {
                    Remove-Item -LiteralPath $item.FullName -Recurse -Force -ErrorAction Stop
                } catch {
                    if (-not $item.PSIsContainer) {
                        $renamed = "$($item.FullName).pending_delete.$stamp"
                        try {
                            Move-Item -LiteralPath $item.FullName -Destination $renamed -Force -ErrorAction Stop
                            $null = [Win32PendingDelete]::MoveFileExW($renamed, $null, 4)
                        } catch {
                            $null = [Win32PendingDelete]::MoveFileExW($item.FullName, $null, 4)
                        }
                    } else {
                        $null = [Win32PendingDelete]::MoveFileExW($item.FullName, $null, 4)
                    }
                }
            }
            $null = [Win32PendingDelete]::MoveFileExW($t.InstallDir, $null, 4)
            Write-Warning "Some locked files in $($t.InstallDir) were renamed and scheduled for deletion on reboot."
        }
    }
}

Write-Output 'VNKR (and any legacy VietRustIME) unregistered cleanly.'
