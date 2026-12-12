# Nimbo (eski adi Ada): derlenmis exe'yi program klasorune koyar ve Baslat menusune kisayol ekler.
# Kullanim: powershell -File install.ps1            (sadece kopyala + kisayol)
#           powershell -File install.ps1 -Autostart (ayrica Windows acilinca baslasin)
param([Alias("Baslangic")][switch]$Autostart)
$kok = Split-Path $MyInvocation.MyCommand.Path
$exe = Join-Path $kok 'program\nimbo.exe'
$yeni = Join-Path $kok 'target\release\nimbo.exe'
$eski = Join-Path $kok 'program\ada.exe'

if (Test-Path $yeni) {
    Get-Process nimbo, ada -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe -or $_.Path -eq $eski } | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    New-Item -ItemType Directory -Force (Split-Path $exe) | Out-Null
    Copy-Item $yeni $exe -Force
    # sicaklik yardimcisi calisiyorsa once kapat (yonetici olmadan kapatilamaz; o zaman eskisi kalir)
    $yardimci = Join-Path $kok 'target\release\nimbo-temperature.exe'
    if (Test-Path $yardimci) {
        try { Copy-Item $yardimci (Join-Path $kok 'program\nimbo-temperature.exe') -Force -ErrorAction Stop } catch { Write-Host 'Sicaklik yardimcisi calisiyor, guncellenmedi' }
    }
    if (Test-Path $eski) { Start-Sleep -Milliseconds 300; Remove-Item $eski -Force -ErrorAction SilentlyContinue }
    Write-Host 'Program kopyalandi'
}

$sh = New-Object -ComObject WScript.Shell
$lnk = $sh.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Nimbo.lnk'))
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = Split-Path $exe
$lnk.IconLocation = "$exe,0"
$lnk.Save()
Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'Ada.lnk') -ErrorAction SilentlyContinue
Write-Host 'Baslat menusu kisayolu tamam'

if ($Autostart) {
    # Ada acilisinda ayarlar.json'daki "baslangicta" degerine gore kaydi kendisi duzeltir
    $ayar = Join-Path $kok 'program\data\settings.json'
    if (Test-Path $ayar) {
        $j = [IO.File]::ReadAllText($ayar, [Text.Encoding]::UTF8) | ConvertFrom-Json
        $j | Add-Member -NotePropertyName baslangicta -NotePropertyValue $true -Force
        # BOM'suz yaz: Ada'nin okuyucusu BOM'u kabul etmez
        [IO.File]::WriteAllText($ayar, ($j | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    }
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Ada -ErrorAction SilentlyContinue
    Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Nimbo -Value "`"$exe`""
    Write-Host 'Baslangicta calisacak'
}

if (-not (Get-Process nimbo -ErrorAction SilentlyContinue)) {
    # Yonetici penceresinden acilirsa Nimbo da yonetici olur ve Explorer'dan dosya birakilamaz: sade yetkiyle ac
    Start-Process explorer.exe -ArgumentList "`"$exe`""
}
