#Requires -RunAsAdministrator
param(
 [ValidateSet('Install','Remove')][string]$Action='Install',
 [string]$GuiHash,[string]$ServiceHash,
 [switch]$MigrateLogonTask,
 [int]$CloseId=0,[string]$PreviousHash
)
$ErrorActionPreference='Stop'
$name='DeskGlimpseBattery'
$dir=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'DeskGlimpseNative'
$exe=Join-Path $dir 'DeskGlimpse.exe'
$svc=Join-Path $dir 'DeskGlimpseBattery.exe'
$taskFile=Join-Path $dir 'PreviousTask.xml'
$log=Join-Path $dir 'Install.log'
function Write-InstallStatus([string]$line) {
 Add-Content -LiteralPath $log -Value $line -Encoding UTF8
}
function Test-ControllerReading {
 for($i=0;$i -lt 10;$i++){
 $v=Get-ItemPropertyValue -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$name\Live" -Name ReadingV1 -ErrorAction SilentlyContinue
 if($v.Length -eq 10){Write-InstallStatus "Battery $($v[8]) power $($v[9])";return}
 Start-Sleep -Milliseconds 500
 }
 Write-InstallStatus 'No current white-mode report'
}
if ($Action -eq 'Remove') {
 $current=Get-CimInstance Win32_Service -Filter "Name='$name'"
 if($current -and $current.PathName -ne ('"'+$svc+'"')){throw 'Unexpected service path'}
 if($current){
 Stop-Service -Name $name
 & "$env:SystemRoot\System32\sc.exe" delete $name
 if($LASTEXITCODE){throw 'Could not remove service'}
 }
 if(Test-Path -LiteralPath $taskFile){
 $task=Get-ScheduledTask -TaskName DeskGlimpse -TaskPath '\'
 if($task.Actions.Execute -ne $exe){throw 'Logon task changed. Restore manually if needed.'}
 Register-ScheduledTask -TaskName DeskGlimpse -TaskPath '\' -Xml (Get-Content -LiteralPath $taskFile -Raw) -Force | Out-Null
 }
 return
}
if(Test-Path -LiteralPath $dir){throw 'Native folder already exists. Check previous installation.'}
if(Get-Service -Name $name -ErrorAction SilentlyContinue){throw 'Service already exists'}
if($MigrateLogonTask){
 $task=Get-ScheduledTask -TaskName DeskGlimpse -TaskPath '\'
 $oldExe=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'DeskGlimpse\DeskGlimpse.exe'
 if($task.Actions.Count -ne 1 -or $task.Actions.Execute -ne $oldExe -or $task.Principal.LogonType -ne 'Interactive'){throw 'Unexpected old task'}
}
if($CloseId){
 $old=Get-Process -Id $CloseId
 if($old.ProcessName -ne 'DeskGlimpse' -or (Get-FileHash -LiteralPath $old.Path).Hash -ne $PreviousHash){throw 'Unexpected previous app'}
}
New-Item -ItemType Directory -Path $dir | Out-Null
try{
 foreach($file in @($exe,$svc)){
 $src=Join-Path $PSScriptRoot (Split-Path -Leaf $file)
 $hash=if($file -eq $exe){$GuiHash}else{$ServiceHash}
 if(!$hash){$hash=(Get-FileHash -LiteralPath $src).Hash}
 [IO.File]::Copy($src,$file,$false)
 if((Get-FileHash -LiteralPath $file).Hash -ne $hash){throw 'Binary verification failed'}
 }
 Write-InstallStatus 'Verified'
 if($MigrateLogonTask){
 Export-ScheduledTask -TaskName DeskGlimpse -TaskPath '\' | Set-Content -LiteralPath $taskFile -Encoding Unicode
 }
 New-Service -Name $name -BinaryPathName ('"'+$svc+'"') -DisplayName 'DeskGlimpse Controller Battery' -StartupType Automatic -Description 'Reads local Flydigi Vader 4 battery and external power for DeskGlimpse.' | Out-Null
 Start-Service $name
 Write-InstallStatus 'Started'
 Test-ControllerReading
 Stop-Service $name
 Start-Service $name
 Write-InstallStatus 'Restarted'
 Test-ControllerReading
 if($MigrateLogonTask){
 $task.Principal.RunLevel='Limited'
 $task.Actions[0].Execute=$exe
 $task.Actions[0].WorkingDirectory=$dir
 $task.Description='DeskGlimpse native desktop widget (standard user)'
 Set-ScheduledTask -InputObject $task | Out-Null
 Write-InstallStatus 'Task migrated'
 }
 if($CloseId){
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class CloseWidget {
 public delegate bool Callback(IntPtr h,IntPtr param);
 [DllImport("user32.dll")] public static extern bool EnumWindows(Callback cb,IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 public static void Close(uint pid){
  EnumWindows(delegate(IntPtr h,IntPtr p){
   uint owner; GetWindowThreadProcessId(h,out owner); if(owner==pid){
   var b=new StringBuilder(256); GetWindowText(h,b,256); if(b.ToString().StartsWith("DeskGlimpse ") && b.ToString().Contains("4 "))PostMessage(h,16,IntPtr.Zero,IntPtr.Zero);}return true;},IntPtr.Zero);
 }
}
"@

 if(!$old.HasExited){
 [CloseWidget]::Close($CloseId)
 if(!$old.WaitForExit(5000)){throw 'Old window did not close'}
 }
 }
 Write-InstallStatus 'Done'
}catch{Write-InstallStatus ($_ | Out-String);throw}
