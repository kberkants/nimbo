# Nimbo: optional CPU temperature setup (AMD Ryzen and Intel).
# Reading the CPU temperature needs the signed PawnIO kernel driver, so it lives in a small helper,
# nimbo-temperature.exe, that runs with admin rights. This script, run once:
#   1. installs PawnIO (namazso.PawnIO via winget) if it is missing,
#   2. registers the helper as a scheduled task that starts at log-on with the highest privileges.
# The helper only writes the temperature to temperature.txt inside its own admin-only folder (Program Files\Nimbo), which Nimbo reads;
# it never writes into a folder normal programs can change. Nimbo itself never runs as admin.
#
# Usage (right-click > Run with PowerShell, or from a terminal):
#   powershell -ExecutionPolicy Bypass -File setup-temperature.ps1           install
#   powershell -ExecutionPolicy Bypass -File setup-temperature.ps1 -Remove   remove the scheduled task
param([switch]$Remove, [switch]$Silent)

$ErrorActionPreference = 'Stop'
$folder = Split-Path $MyInvocation.MyCommand.Path
$task = 'Nimbo Temperature'

# ask for admin rights (UAC) if we do not have them
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$($MyInvocation.MyCommand.Path)`"")
    if ($Remove) { $argList += '-Remove' }
    if ($Silent) { $argList += '-Silent' }
    try {
        Start-Process (Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe') -Verb RunAs -ArgumentList $argList
    } catch {
        Write-Host 'Administrator permission was cancelled. Temperature setup skipped.'
    }
    exit 0
}

if ($Remove) {
    Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
    Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
    Get-Process nimbo-temperature -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    Remove-Item -LiteralPath (Join-Path $env:ProgramFiles 'Nimbo') -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "Removed the '$task' task and the helper copy in Program Files. (PawnIO stays installed; remove it from Apps if you like.)"
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit
}

$helper = Join-Path $folder 'nimbo-temperature.exe'
if (-not (Test-Path -LiteralPath $helper)) {
    Write-Host "nimbo-temperature.exe was not found next to this script ($folder)."
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}

$pawnio = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO' -ErrorAction SilentlyContinue
if ($pawnio) {
    Write-Host "PawnIO is already installed ($($pawnio.DisplayVersion))."
} else {
    Write-Host 'Installing PawnIO (signed driver by namazso) with winget...'
    if (Get-Command winget -ErrorAction SilentlyContinue) {
        try {
            winget install --id namazso.PawnIO -e --accept-package-agreements --accept-source-agreements
        } catch {}
    }
    if (-not (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO' -ErrorAction SilentlyContinue)) {
        Write-Host 'PawnIO could not be installed. Install it from https://pawnio.eu and run this script again.'
        if (-not $Silent) { Read-Host 'Press Enter to close' }
        exit 1
    }
}

# The helper runs with admin rights, so it must not sit in a folder normal programs can write to:
# copy it to Program Files (admin-only); it writes its output next to itself, also in that admin-only folder.
$installDir = Join-Path $env:ProgramFiles 'Nimbo'
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Get-Process nimbo-temperature -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
$secureHelper = Join-Path $installDir 'nimbo-temperature.exe'
Copy-Item -LiteralPath $helper -Destination $secureHelper -Force

$user = "$env:USERDOMAIN\$env:USERNAME"
$action = New-ScheduledTaskAction -Execute $secureHelper -WorkingDirectory $installDir
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $user
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
Register-ScheduledTask -TaskName $task -Action $action -Trigger $trigger -Settings $settings -Principal $principal -Force | Out-Null
Start-ScheduledTask -TaskName $task
Write-Host "Done. The CPU temperature shows up in Nimbo's System tab within a few seconds."
if (-not $Silent) { Read-Host 'Press Enter to close' }
