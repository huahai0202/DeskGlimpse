@echo off
setlocal
cd /d "%~dp0"
set "fx=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319"
"%fx%\csc.exe" /nologo /target:winexe /optimize+ /out:HeadsetMeter.exe /r:"%fx%\WPF\PresentationFramework.dll" /r:"%fx%\WPF\PresentationCore.dll" /r:"%fx%\WPF\WindowsBase.dll" /r:"%fx%\System.Xaml.dll" /r:"%fx%\System.Runtime.dll" /r:"%fx%\System.Runtime.InteropServices.WindowsRuntime.dll" /r:"%fx%\System.Runtime.WindowsRuntime.dll" /r:"%WINDIR%\System32\WinMetadata\Windows.Foundation.winmd" /r:"%WINDIR%\System32\WinMetadata\Windows.Devices.winmd" /r:"%WINDIR%\System32\WinMetadata\Windows.Gaming.winmd" /r:"%WINDIR%\System32\WinMetadata\Windows.System.winmd" /r:"%fx%\System.Runtime.Serialization.dll" XuanchengWeather.cs DayArt.cs AudioDevices.cs SmoothText.cs Widget.cs DesktopMode.cs Gamepad.cs VaderXbox.cs VaderArt.cs EarbudArt.cs
if errorlevel 1 exit /b 1
echo Built HeadsetMeter.exe
