#requires -Version 7
param(
    [Parameter(Mandatory)][string]$WixBin,
    [Parameter(Mandatory)][string]$ExePath,
    [string]$OutputDir = "$PSScriptRoot\bin"
)
$ErrorActionPreference = 'Stop'
$exe = (Get-Item -LiteralPath $ExePath).FullName
if ([IO.Path]::GetFileName($exe) -cne 'DeskGlimpse.exe') { throw 'Expected DeskGlimpse.exe' }
$version = (Select-String -List -Path "$PSScriptRoot\../rust/Cargo.toml" -Pattern '^version\s*=\s*"(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
$out = (New-Item -ItemType Directory -Path $OutputDir -Force).FullName
$obj = (New-Item -ItemType Directory -Path "$out\obj" -Force).FullName
$icon = (Get-Item "$PSScriptRoot\../rust/assets/DeskGlimpse.ico").FullName
$battery = "$obj\DeskGlimpse-Battery-x64.msi"

function Build-Package($name, $path) {
    & "$WixBin/candle.exe" -nologo -arch x64 "-dVersion=$version" "-dExe=$exe" "-dIcon=$icon" "-dBattery=$battery" -out "$obj\$name.wixobj" "$PSScriptRoot\$name.wxs"
    if ($LASTEXITCODE) { throw "candle failed for $name" }
    & "$WixBin/light.exe" -nologo -ext "$WixBin/WixUIExtension.dll" -cultures:zh-cn -spdb -out $path "$obj\$name.wixobj"
    if ($LASTEXITCODE) { throw "light failed for $name" }
}

Build-Package Battery $battery
$net = "$env:windir\Microsoft.NET\Framework64\v4.0.30319"
$gzip = "$obj\app.gz"
$stream = [IO.Compression.GZipStream]::new([IO.File]::Create($gzip),[IO.Compression.CompressionLevel]::Optimal)
try { $stream.Write([IO.File]::ReadAllBytes($exe)) } finally { $stream.Dispose() }
if ((Get-Item $exe).VersionInfo.FileVersion -ne $version) { throw 'Rebuild the Rust binary first' }
"[assembly:System.Reflection.AssemblyVersion(""$version.0"")]" | Set-Content "$obj\version.cs"
$argsCommon = @('/nologo','/utf8output','/optimize+','/platform:x64','/codepage:65001',"/win32icon:$icon",
    "/resource:$icon,logo","/resource:$gzip,app","/resource:$battery,battery","/resource:$PSScriptRoot\Shell.xaml,ui",
    "/r:$net\WPF\PresentationFramework.dll","/r:$net\WPF\PresentationCore.dll","/r:$net\WPF\WindowsBase.dll",
    "/r:$net\System.Xaml.dll","$PSScriptRoot\Setup.cs","$PSScriptRoot\Package.cs","$obj\version.cs")
& "$net\csc.exe" /target:exe /define:TEST "/out:$obj\Smoke.exe" @argsCommon "$PSScriptRoot\Smoke.cs"
if ($LASTEXITCODE) { throw 'Test compilation failed' }
& "$obj\Smoke.exe" $exe "$obj\preview.png"
if ($LASTEXITCODE) { throw 'Installer smoke test failed' }
$setup = "$out\DeskGlimpse-Setup-$version-x64.exe"
& "$net\csc.exe" /target:winexe "/out:$setup" @argsCommon
if ($LASTEXITCODE) { throw 'Setup compilation failed' }
Get-FileHash $setup
