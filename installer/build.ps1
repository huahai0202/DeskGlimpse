#requires -Version 7
param(
    [Parameter(Mandatory)][string]$WixBin,
    [Parameter(Mandatory)][string]$ExePath,
    [string]$OutputDir = "$PSScriptRoot/bin"
)
$ErrorActionPreference = 'Stop'
$exe = (Get-Item -LiteralPath $ExePath).FullName
if ([IO.Path]::GetFileName($exe) -cne 'DeskGlimpse.exe') { throw 'Expected DeskGlimpse.exe' }
$version = (Select-String -List -Path "$PSScriptRoot/../rust/Cargo.toml" -Pattern '^version\s*=\s*"(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
$out = (New-Item -ItemType Directory -Path $OutputDir -Force).FullName
$obj = (New-Item -ItemType Directory -Path "$out/obj" -Force).FullName
$icon = "$obj/DeskGlimpse.ico"
$battery = "$obj/DeskGlimpse-Battery-x64.msi"

function Build-Package($name, $path) {
    & "$WixBin/candle.exe" -nologo -arch x64 "-dVersion=$version" "-dExe=$exe" "-dIcon=$icon" "-dBattery=$battery" -out "$obj/$name.wixobj" "$PSScriptRoot/$name.wxs"
    if ($LASTEXITCODE) { throw "candle failed for $name" }
    & "$WixBin/light.exe" -nologo -ext "$WixBin/WixUIExtension.dll" -cultures:zh-cn -spdb -out $path "$obj/$name.wixobj"
    if ($LASTEXITCODE) { throw "light failed for $name" }
}

# Draw a high-resolution clock mark for shortcuts and Windows Settings.
Add-Type -AssemblyName System.Drawing
$bmp = [Drawing.Bitmap]::new(256,256)
$graphics = [Drawing.Graphics]::FromImage($bmp)
$graphics.SmoothingMode = 'AntiAlias'
$graphics.FillEllipse([Drawing.Brushes]::MidnightBlue,4,4,248,248)
$pen = [Drawing.Pen]::new([Drawing.Color]::LightSkyBlue,16)
$pen.StartCap = $pen.EndCap = 'Round'
$graphics.DrawArc($pen,34,34,188,188,-42,336)
$pen.Color = [Drawing.Color]::White
$graphics.DrawLine($pen,128,74,128,128)
$graphics.DrawLine($pen,128,128,173,153)
$stream = [IO.MemoryStream]::new()
$bmp.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
[IO.File]::WriteAllBytes($icon, [byte[]](@(0,0,1,0,1,0,0,0,0,0,1,0,32,0) + [BitConverter]::GetBytes([int]$stream.Length) + @(22,0,0,0) + $stream.ToArray()))
$stream.Dispose()
$pen.Dispose()
$graphics.Dispose()
$bmp.Dispose()

Build-Package Battery $battery
Build-Package DeskGlimpse "$out/DeskGlimpse-Setup-x64.msi"
Get-FileHash "$out/DeskGlimpse-Setup-x64.msi"
