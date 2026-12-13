# Copies the built Nimbo binary into program\, adds a Start Menu shortcut, and starts Nimbo.
# Usage: powershell -File install.ps1            (copy + Start Menu shortcut)
#        powershell -File install.ps1 -Autostart (also start with Windows)
param([Alias("Baslangic")][switch]$Autostart)
$root = Split-Path $MyInvocation.MyCommand.Path
$progDir = Join-Path $root 'program'
$exe = Join-Path $progDir 'nimbo.exe'
$built = Join-Path $root 'target\release\nimbo.exe'
$legacy = Join-Path $progDir 'ada.exe'

if (Test-Path -LiteralPath $built) {
    Get-Process nimbo, ada -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe -or $_.Path -eq $legacy } | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    New-Item -ItemType Directory -Force -Path $progDir | Out-Null
    Copy-Item -LiteralPath $built -Destination $exe -Force
    $helper = Join-Path $root 'target\release\nimbo-temperature.exe'
    if (Test-Path -LiteralPath $helper) {
        try { Copy-Item -LiteralPath $helper -Destination (Join-Path $progDir 'nimbo-temperature.exe') -Force -ErrorAction Stop } catch { Write-Host 'Temperature helper is running, skipped update' }
    }
    $setupTemp = Join-Path $root 'setup-temperature.ps1'
    if (Test-Path -LiteralPath $setupTemp) {
        Copy-Item -LiteralPath $setupTemp -Destination (Join-Path $progDir 'setup-temperature.ps1') -Force
    }
    if (Test-Path -LiteralPath $legacy) { Start-Sleep -Milliseconds 300; Remove-Item -LiteralPath $legacy -Force -ErrorAction SilentlyContinue }
    Write-Host 'Copied Nimbo to program\'
}

$sh = New-Object -ComObject WScript.Shell
$lnk = $sh.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Nimbo.lnk'))
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = $progDir
$lnk.IconLocation = "$exe,0"
$lnk.Save()
Remove-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('Programs')) 'Ada.lnk') -ErrorAction SilentlyContinue
Write-Host 'Start Menu shortcut updated'

if ($Autostart) {
    $dataDir = Join-Path $progDir 'data'
    $settingsPath = Join-Path $dataDir 'settings.json'
    New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
    $utf8NoBom = New-Object Text.UTF8Encoding $false
    if (Test-Path -LiteralPath $settingsPath) {
        $j = [IO.File]::ReadAllText($settingsPath, [Text.Encoding]::UTF8) | ConvertFrom-Json
        $j | Add-Member -NotePropertyName baslangicta -NotePropertyValue $true -Force
        [IO.File]::WriteAllText($settingsPath, ($j | ConvertTo-Json -Depth 10), $utf8NoBom)
    } else {
        [IO.File]::WriteAllText($settingsPath, '{"baslangicta":true}', $utf8NoBom)
    }
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Ada -ErrorAction SilentlyContinue
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Nimbo -Value "`"$exe`""
    Write-Host 'Autostart enabled'
}

if (-not (Get-Process nimbo -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })) {
    # Launch via explorer.exe so Nimbo stays unelevated even if run from an admin shell (required for file drag-and-drop).
    Start-Process explorer.exe -ArgumentList "`"$exe`""
}
