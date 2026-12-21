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
        Start-Process (Join-Path ([Environment]::GetFolderPath('Windows')) 'System32\WindowsPowerShell\v1.0\powershell.exe') -Verb RunAs -ArgumentList $argList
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
    Remove-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Nimbo') -Recurse -Force -ErrorAction SilentlyContinue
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
    $winget = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Microsoft\WindowsApps\winget.exe'
    if (-not (Test-Path -LiteralPath $winget -PathType Leaf)) {
        $komut = Get-Command winget -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($komut -and ($komut.Path -match '(?i)\\(WindowsApps|SystemApps)\\')) { $winget = $komut.Path } else { $winget = $null }
    }
    if ($winget) {
        try {
            & $winget install --id namazso.PawnIO --version 2.2.0 -e --accept-package-agreements --accept-source-agreements
        } catch {}
    } else {
        Write-Host 'winget was not found in WindowsApps; skipping winget install.'
    }
    if (-not (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO' -ErrorAction SilentlyContinue)) {
        Write-Host 'PawnIO could not be installed. Install it from https://pawnio.eu and run this script again.'
        if (-not $Silent) { Read-Host 'Press Enter to close' }
        exit 1
    }
}

# The helper runs with admin rights, so it must not sit in a folder normal programs can write to:
# copy it to Program Files (admin-only); it writes its output next to itself, also in that admin-only folder.
$installDir = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Nimbo'
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Get-Process nimbo-temperature -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
# This copy is registered below to run at logon with highest privileges, so verify it first:
# a regular file (not a reparse point), from a folder standard users cannot write to,
# matching its mandatory .sha256 sidecar (missing, non-regular, or user-writable sidecar aborts setup).
$src = Get-Item -LiteralPath $helper -Force
if ($src.PSIsContainer -or $src.Length -eq 0 -or (($src.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0)) {
    Write-Host 'nimbo-temperature.exe is not a regular file. Setup aborted.'
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}
function Test-WritableByStandardUsers([string]$Path, [string]$What) {
    $writeRights = [Security.AccessControl.FileSystemRights]::Write -bor [Security.AccessControl.FileSystemRights]::Delete -bor [Security.AccessControl.FileSystemRights]::Modify -bor [Security.AccessControl.FileSystemRights]::FullControl
    $trustedSids = @('S-1-5-18', 'S-1-5-32-544', 'S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464') # SYSTEM, Administrators, TrustedInstaller
    try { $acl = Get-Acl -LiteralPath $Path } catch {
        Write-Host "Could not verify the $What is trusted ($Path). Setup aborted."
        if (-not $Silent) { Read-Host 'Press Enter to close' }
        exit 1
    }
    try { $owner = $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value } catch { return $true }
    if ($trustedSids -notcontains $owner) { return $true }
    $untrusted = $false
    foreach ($rule in $acl.Access) {
        if ($rule.AccessControlType -ne 'Allow' -or (($rule.FileSystemRights -band $writeRights) -eq 0)) { continue }
        try { $sid = $rule.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value } catch { $untrusted = $true; break }
        if ($trustedSids -notcontains $sid) { $untrusted = $true; break }
    }
    return $untrusted
}
if (Test-WritableByStandardUsers -Path $folder -What 'source folder') {
    Write-Host "The source folder ($folder) is writable by standard users. Move this script and nimbo-temperature.exe into an admin-owned folder (e.g. Program Files) and run setup again."
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}
if (Test-WritableByStandardUsers -Path $helper -What 'helper file') {
    Write-Host "nimbo-temperature.exe ($helper) is writable by standard users. Move this script and nimbo-temperature.exe into an admin-owned folder (e.g. Program Files) and run setup again."
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}
$hashFile = "$helper.sha256"
$hashItem = Get-Item -LiteralPath $hashFile -Force -ErrorAction SilentlyContinue
if (-not $hashItem -or $hashItem.PSIsContainer -or (($hashItem.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0)) {
    Write-Host 'nimbo-temperature.exe.sha256 is missing or not a regular file. Setup aborted.'
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}
if (Test-WritableByStandardUsers -Path $hashFile -What 'checksum file') {
    Write-Host "nimbo-temperature.exe.sha256 ($hashFile) is writable by standard users. Setup aborted."
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}
$srcHash = (Get-FileHash -LiteralPath $helper -Algorithm SHA256).Hash
$expected = (((Get-Content -LiteralPath $hashFile -Raw) -split '\s+')[0]).Trim().ToUpperInvariant()
if ($expected -ne $srcHash) {
    Write-Host 'nimbo-temperature.exe does not match nimbo-temperature.exe.sha256. Setup aborted.'
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}
$secureHelper = Join-Path $installDir 'nimbo-temperature.exe'
Copy-Item -LiteralPath $helper -Destination $secureHelper -Force
if ((Get-FileHash -LiteralPath $secureHelper -Algorithm SHA256).Hash -ne $srcHash) {
    Write-Host 'The copied helper does not match the verified source. Setup aborted.'
    if (-not $Silent) { Read-Host 'Press Enter to close' }
    exit 1
}

$user = "$env:USERDOMAIN\$env:USERNAME"
$action = New-ScheduledTaskAction -Execute $secureHelper -WorkingDirectory $installDir
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $user
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
Register-ScheduledTask -TaskName $task -Action $action -Trigger $trigger -Settings $settings -Principal $principal -Force | Out-Null
Start-ScheduledTask -TaskName $task
Write-Host "Done. The CPU temperature shows up in Nimbo's System tab within a few seconds."
if (-not $Silent) { Read-Host 'Press Enter to close' }
