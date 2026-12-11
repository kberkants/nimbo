# Nimbo: islemci sicakligi icin bir kerelik kurulum. YONETICI olarak calisir (UAC sorar).
# 1) PawnIO surucusunu kurar (namazso/PawnIO.Setup, imzali).
# 2) nimbo-sicaklik.exe'yi "Nimbo Sicaklik" adli gorevle, oturum acilinca en yuksek yetkiyle calisacak sekilde kaydeder.
param([string]$Kurulum)
$kok = Split-Path $MyInvocation.MyCommand.Path
$yardimci = Join-Path $kok 'program\nimbo-sicaklik.exe'
$gunluk = Join-Path $kok 'program\veri\kur-sicaklik.log'
function Yaz($m) { Add-Content -Path $gunluk -Value ("{0} {1}" -f (Get-Date -Format 'HH:mm:ss'), $m) }

$pawnio = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO' -ErrorAction SilentlyContinue
if (-not $pawnio) {
    if (-not $Kurulum -or -not (Test-Path $Kurulum)) { Yaz 'PawnIO kurulum dosyasi yok'; exit 1 }
    Yaz 'PawnIO kuruluyor'
    $p = Start-Process -FilePath $Kurulum -Wait -PassThru
    Yaz "PawnIO kurulumu bitti, kod $($p.ExitCode)"
} else {
    Yaz "PawnIO zaten kurulu: $($pawnio.DisplayVersion)"
}

$eylem = New-ScheduledTaskAction -Execute $yardimci -WorkingDirectory (Split-Path $yardimci)
$tetik = New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME"
$ayar = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
$kim = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Highest
Unregister-ScheduledTask -TaskName 'Ada Sicaklik' -Confirm:$false -ErrorAction SilentlyContinue
Register-ScheduledTask -TaskName 'Nimbo Sicaklik' -Action $eylem -Trigger $tetik -Settings $ayar -Principal $kim -Force | Out-Null
Yaz 'Gorev kaydedildi'
Start-ScheduledTask -TaskName 'Nimbo Sicaklik'
Yaz 'Gorev baslatildi'
