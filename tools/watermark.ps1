# Rebuild embedded UI bitmaps from the untrimmed Factory Trainer signature.
param([Parameter(Mandatory)][string]$Source)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationCore
$src=[Windows.Media.Imaging.BitmapFrame]::Create([Uri](Resolve-Path -LiteralPath $Source).Path)
if ($src.PixelWidth -ne 3 * $src.PixelHeight) { throw 'Expected the 3:1 moon-jade.png source.' }
foreach ($dpi in 96,120,144,192) {
    $height=[int][math]::Floor(98*$dpi/96)
    $width=3*$height
    $target=Join-Path $PSScriptRoot "../assets/brand/moon-jade-watermark-$dpi.bgra"
    $scale=[Windows.Media.ScaleTransform]::new($width/$src.PixelWidth,$height/$src.PixelHeight)
    $scaled=[Windows.Media.Imaging.TransformedBitmap]::new($src,$scale)
    $image=[Windows.Media.Imaging.FormatConvertedBitmap]::new($scaled,[Windows.Media.PixelFormats]::Pbgra32,$null,0)
    if ($image.PixelWidth -ne $width -or $image.PixelHeight -ne $height) { throw 'Unexpected bitmap dimensions.' }
    $bytes=[byte[]]::new($width*$height*4+8)
    [BitConverter]::GetBytes($width).CopyTo($bytes,0)
    [BitConverter]::GetBytes($height).CopyTo($bytes,4)
    $image.CopyPixels($bytes,4*$width,8)
    [IO.File]::WriteAllBytes($target,$bytes)
}
