# Nimbo simgesi: nimbo.svg'yi (secilen logo, G2-08) Edge ile 512 piksel resme cevirir, kuculterek
# birden fazla boyutu tek bir .ico dosyasina (PNG icerikli) yazar. build.rs nimbo.ico'yu exe'ye gomer.
param([string]$Svg = (Join-Path $PSScriptRoot 'nimbo.svg'),
      [string]$Cikti = (Join-Path $PSScriptRoot 'nimbo.ico'),
      [string]$Png = (Join-Path $PSScriptRoot 'nimbo-256.png'))
Add-Type -AssemblyName System.Drawing
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
$gecici = Join-Path $env:TEMP 'nimbo-svg'
New-Item -ItemType Directory -Force $gecici | Out-Null
$svgMetin = [IO.File]::ReadAllText($Svg) -replace 'width="256" height="256"', 'width="512" height="512"'
$html = "<!DOCTYPE html><html><body style='margin:0;background:transparent'>$svgMetin</body></html>"
[IO.File]::WriteAllText("$gecici\s.html", $html)
$buyuk = "$gecici\buyuk.png"
Remove-Item $buyuk -ErrorAction SilentlyContinue
& $edge --headless=new --disable-gpu --hide-scrollbars --default-background-color=00000000 `
    --window-size=512,512 "--screenshot=$buyuk" "--user-data-dir=$gecici\profil" "file:///$gecici/s.html" 2>$null | Out-Null
for ($i = 0; $i -lt 50 -and -not (Test-Path $buyuk); $i++) { Start-Sleep -Milliseconds 200 }
if (-not (Test-Path $buyuk)) { Write-Error 'Edge resmi uretemedi'; exit 1 }
$kaynak = [Drawing.Bitmap]::FromFile($buyuk)

function Kucult([int]$n) {
    $b = New-Object Drawing.Bitmap $n, $n, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($b)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.SmoothingMode = 'AntiAlias'
    $g.Clear([Drawing.Color]::Transparent)
    $g.DrawImage($kaynak, (New-Object Drawing.Rectangle 0, 0, $n, $n), 0, 0, 512, 512, 'Pixel')
    $g.Dispose(); return $b
}

$boylar = 16, 20, 24, 32, 40, 48, 64, 128, 256
$pngler = @()
foreach ($n in $boylar) {
    $bmp = Kucult $n
    $ms = New-Object IO.MemoryStream
    $bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Png)
    if ($n -eq 256) { $bmp.Save($Png, [Drawing.Imaging.ImageFormat]::Png) }
    $pngler += , @($n, $ms.ToArray())
    $bmp.Dispose()
}
$kaynak.Dispose()

# Adanin bostaki seridi icin zeminsiz maskot (hale + bulut), seridin ortasina konur
$maskot = Join-Path $PSScriptRoot 'nimbo-mascot.png'
$m = [IO.File]::ReadAllText($Svg) -replace '<rect x="8"[^>]*/>', '' -replace '<rect x="10"[^>]*/>', '' -replace '<circle cx="128" cy="124" r="96"[^>]*/>', ''
$m = $m -replace 'viewBox="0 0 256 256" width="256" height="256"', 'viewBox="26 46 204 148" width="816" height="592"'
[IO.File]::WriteAllText("$gecici\m.html", "<!DOCTYPE html><html><body style='margin:0;background:transparent'>$m</body></html>")
Remove-Item $maskot -ErrorAction SilentlyContinue
& $edge --headless=new --disable-gpu --hide-scrollbars --default-background-color=00000000 `
    --window-size=816,592 "--screenshot=$maskot" "--user-data-dir=$gecici\profil" "file:///$gecici/m.html" 2>$null | Out-Null
for ($i = 0; $i -lt 50 -and -not (Test-Path $maskot); $i++) { Start-Sleep -Milliseconds 200 }
$fs = [IO.File]::Create($Cikti)
$w = New-Object IO.BinaryWriter $fs
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$pngler.Count)
$ofs = 6 + 16 * $pngler.Count
foreach ($p in $pngler) {
    $n = $p[0]; $veri = $p[1]
    $w.Write([byte]($(if ($n -ge 256) { 0 } else { $n }))); $w.Write([byte]($(if ($n -ge 256) { 0 } else { $n })))
    $w.Write([byte]0); $w.Write([byte]0); $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$veri.Length); $w.Write([uint32]$ofs)
    $ofs += $veri.Length
}
foreach ($p in $pngler) { $w.Write([byte[]]$p[1]) }
$w.Close()
Write-Host "Yazildi: $Cikti"
