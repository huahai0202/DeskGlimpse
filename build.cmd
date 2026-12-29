@echo off
setlocal
cd /d "%~dp0"
set "fx=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319"
set "compiler=%fx%\csc.exe"
set "refs=/r:"%fx%\WPF\PresentationFramework.dll" /r:"%fx%\WPF\PresentationCore.dll" /r:"%fx%\WPF\WindowsBase.dll" /r:"%fx%\System.Xaml.dll" /r:"%fx%\System.Security.dll""
set "refs=%refs% /r:"%fx%\System.Runtime.dll" /r:"%fx%\System.Runtime.InteropServices.WindowsRuntime.dll" /r:"%fx%\System.Runtime.WindowsRuntime.dll""
set "refs=%refs% /r:"%WINDIR%\System32\WinMetadata\Windows.Foundation.winmd" /r:"%WINDIR%\System32\WinMetadata\Windows.Devices.winmd""
set "refs=%refs% /r:"%WINDIR%\System32\WinMetadata\Windows.Gaming.winmd" /r:"%WINDIR%\System32\WinMetadata\Windows.System.winmd" /r:"%fx%\System.Runtime.Serialization.dll""
set "sources=Widget.cs Dashboard.cs Panel.cs DeviceRow.cs SmoothText.cs DesktopMode.cs"
set "sources=%sources% Preferences.cs Settings.cs WeatherSettings.cs AlertDetails.cs WeatherSignals.cs WeatherPanel.cs SettingsTheme.cs Wallpaper.cs"
set "sources=%sources% Place.cs QWeather.cs XuanchengWeather.cs RainNotice.cs DayArt.cs"
set "sources=%sources% AudioDevices.cs EarbudArt.cs Gamepad.cs VaderXbox.cs VaderHid.cs VaderArt.cs"

if /i "%~1"=="test" goto test
"%compiler%" /nologo /codepage:65001 /target:winexe /optimize+ /out:HeadsetMeter.exe %refs% %sources%
if errorlevel 1 exit /b 1
echo Built HeadsetMeter.exe
exit /b 0

:test
if not exist "bin\tests" mkdir "bin\tests"
for %%T in (XboxTests RefreshTests FeatureTests StateTests WeatherTests SignalsTests) do (
    echo Running %%T
    "%compiler%" /nologo /codepage:65001 /platform:x64 /target:exe /main:%%T /out:bin\tests\%%T.exe %refs% %sources% tests\%%T.cs
    if errorlevel 1 exit /b 1
    "bin\tests\%%T.exe"
    if errorlevel 1 exit /b 1
)
echo All tests passed.
