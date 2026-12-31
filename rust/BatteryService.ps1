#Requires -RunAsAdministrator
param(
    [ValidateSet('Install','Upgrade','Remove')][string]$Action='Install',
    [string]$GuiHash,
    [switch]$MigrateLogonTask
)
$ErrorActionPreference='Stop'
$name='DeskGlimpseBattery'
$dir=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'DeskGlimpseNative'
$exe=Join-Path $dir 'DeskGlimpse.exe'
$legacy=Join-Path $dir 'DeskGlimpseBattery.exe'
$serviceCommand='"'+$exe+'" --battery-service'
$taskFile=Join-Path $dir 'PreviousTask.xml'
$current=Get-CimInstance Win32_Service -Filter "Name='$name'"
if($current -and $current.PathName -notin @($serviceCommand,('"'+$legacy+'"'))){
    throw 'Unexpected service executable'
}
if((Test-Path -LiteralPath $dir) -and ((Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint)){
    throw 'Refusing a redirected installation folder'
}
function Set-BatteryCommand([string]$Command){
    $result=Invoke-CimMethod -InputObject $current -MethodName Change -Arguments @{PathName=$Command}
    if($result.ReturnValue -ne 0){throw "Service configuration failed: $($result.ReturnValue)"}
}
if($Action -eq 'Remove'){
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
if($Action -eq 'Upgrade'){
    if(!$current -or !(Test-Path -LiteralPath $exe)){throw 'No existing service installation'}
    if(Get-Process -Name DeskGlimpse -ErrorAction SilentlyContinue | Where-Object {$_.SessionId -ne 0 -and $_.Path -eq $exe}){
        throw 'Exit the desktop widget first'
    }
}else{
    if($current -or (Test-Path -LiteralPath $dir)){throw 'Check previous installation or use Upgrade'}
    if($MigrateLogonTask){
        $task=Get-ScheduledTask -TaskName DeskGlimpse -TaskPath '\'
        $oldExe=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'DeskGlimpse\DeskGlimpse.exe'
        if($task.Actions.Count -ne 1 -or $task.Actions.Execute -ne $oldExe -or $task.Principal.LogonType -ne 'Interactive'){throw 'Unexpected old task'}
    }
    New-Item -ItemType Directory -Path $dir | Out-Null
}
$src=Join-Path $PSScriptRoot 'DeskGlimpse.exe'
if(!$GuiHash){$GuiHash=(Get-FileHash -LiteralPath $src).Hash}
$stage=Join-Path $dir ([IO.Path]::GetRandomFileName())
$backup=Join-Path $dir ([IO.Path]::GetRandomFileName())
$replaced=$false
$created=$false
try{
    [IO.File]::Copy($src,$stage,$false)
    if((Get-FileHash -LiteralPath $stage).Hash -ne $GuiHash){throw 'Binary verification failed'}
    if($current){
        Stop-Service -Name $name
        [IO.File]::Replace($stage,$exe,$backup)
        $replaced=$true
        Set-BatteryCommand $serviceCommand
    }else{
        [IO.File]::Move($stage,$exe)
        New-Service -Name $name -BinaryPathName $serviceCommand -DisplayName 'DeskGlimpse Controller Battery' -StartupType Automatic -Description 'Reads local Flydigi Vader 4 battery and external power for DeskGlimpse.' | Out-Null
        $created=$true
    }
    Start-Service $name
    Start-Sleep -Milliseconds 1500
    $check=Get-CimInstance Win32_Service -Filter "Name='$name'"
    if($check.State -ne 'Running' -or $check.PathName -ne $serviceCommand){throw 'Service startup failed'}
    if($created -and $MigrateLogonTask){
        Export-ScheduledTask -TaskName DeskGlimpse -TaskPath '\' | Set-Content -LiteralPath $taskFile -Encoding Unicode
        $task.Principal.RunLevel='Limited'
        $task.Actions[0].Execute=$exe
        $task.Actions[0].WorkingDirectory=$dir
        $task.Description='DeskGlimpse native desktop widget (standard user)'
        Set-ScheduledTask -InputObject $task | Out-Null
    }
}catch{
    if($replaced){
        Stop-Service $name
        [IO.File]::Replace($backup,$exe,$stage)
        Set-BatteryCommand $current.PathName
    }
    if($current -and $current.State -eq 'Running'){Start-Service $name}
    if($created){
        Stop-Service $name
        & "$env:SystemRoot\System32\sc.exe" delete $name
    }
    throw
}finally{
    if(Test-Path -LiteralPath $stage){Remove-Item -LiteralPath $stage}
}
if($replaced){
    Remove-Item -LiteralPath $backup
    if($current.PathName -eq ('"'+$legacy+'"') -and (Test-Path -LiteralPath $legacy)){
        Remove-Item -LiteralPath $legacy
    }
}
Get-Service $name
