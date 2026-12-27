# Run explicitly from an elevated 64-bit Windows PowerShell session.
param([Parameter(Mandatory=$true)][ValidateSet("Install","Start","Remove")][string]$Action)
$ErrorActionPreference = 'Stop'
$service = 'HeadsetMeterVader4'
$dest = Join-Path $env:SystemRoot 'System32\drivers\HeadsetMeterVader4.sys'
$source = Join-Path $PSScriptRoot 'Xbox360Filter64.sys'
$expected = '04f6e18f5b08bfee0411e2e75897b7dea74f9baf83148e84dc59516ebab58913'
$sc = Join-Path $env:SystemRoot 'System32\sc.exe'
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if (![Environment]::Is64BitProcess -or !$principal.IsInRole([Security.Principal.WindowsBuiltinRole]::Administrator)) {
    throw 'Use an elevated 64-bit Windows PowerShell session.'
}
function Confirm-VaderFile([string]$Path) {
    if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $expected) {
        throw 'Unexpected driver file.'
    }
    if ((Get-AuthenticodeSignature -LiteralPath $Path).Status -ne 'Valid') {
        throw 'Driver signature not validated by Windows. Do not continue.'
    }
}
function Invoke-VaderService([string[]]$Arguments) {
    & $sc @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Service operation failed ($LASTEXITCODE)." }
}
$key = "HKLM:\SYSTEM\CurrentControlSet\Services\$service"
if ($Action -eq 'Install') {
    if ((Test-Path $key) -or (Test-Path $dest) -or (Test-Path 'HKLM:\SYSTEM\CurrentControlSet\Services\Xbox360Filter64.sys')) {
        throw 'Existing driver or service found. No changes made.'
    }
    Confirm-VaderFile $source
    if ((Read-Host "Register the Flydigi kernel driver (manual start) and start it now? Type YES") -cne 'YES') { return }
    [IO.File]::Copy($source,$dest,$false)
    try {
        Confirm-VaderFile $dest
        Invoke-VaderService -Arguments @('create',$service,'type=','kernel','start=','demand','binPath=',$dest)
    } catch {
        if (!(Test-Path $key)) { Remove-Item -LiteralPath $dest }
        throw
    }
}
$config = Get-ItemProperty -LiteralPath $key
if (($config.ImagePath -ne $dest -and $config.ImagePath -ne ("\??\"+$dest)) -or $config.Type -ne 1) {
    throw 'Unexpected service configuration.'
}
if ($Action -eq 'Remove') {
    if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash -ne $expected) { throw 'Unexpected file.' }
    if ((Read-Host 'Remove only the HeadsetMeterVader4 driver? Type YES') -cne 'YES') { return }
    & $sc stop $service
    if ($LASTEXITCODE -notin @(0,1062)) { throw 'Close HeadsetMeter and restart Windows before retrying removal.' }
    Invoke-VaderService -Arguments @('delete',$service)
    Remove-Item -LiteralPath $dest
} else {
    Confirm-VaderFile $dest
    Invoke-VaderService -Arguments @('start',$service)
}
