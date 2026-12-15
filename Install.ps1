# Optional per-user install from an extracted release or a local build. No elevation required.
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$here=Join-Path $PSScriptRoot 'MW2Control.exe'
$source=if(Test-Path -LiteralPath $here){$here}else{Join-Path $PSScriptRoot 'dist\MW2Control.exe'}
if(!(Test-Path -LiteralPath $source -PathType Leaf)){throw 'Extract the release or build MW2 Control first.'}
if(Get-Process -Name MW2Control -ErrorAction SilentlyContinue){throw 'Choose Exit and restore in the tray, then retry.'}
$folder=Join-Path $env:LOCALAPPDATA 'Programs\MW2 Control'
$exe=Join-Path $folder 'MW2Control.exe'
[IO.Directory]::CreateDirectory($folder) | Out-Null
if((Get-Item -LiteralPath $folder -Force).LinkType){throw 'Linked installation folders are unsupported.'}
if((Resolve-Path -LiteralPath $source).Path -ne $exe){
    $temp=Join-Path $folder ([guid]::NewGuid().ToString()+'.tmp')
    try {
        Copy-Item -LiteralPath $source -Destination $temp
        if((Get-FileHash -LiteralPath $temp).Hash -ne (Get-FileHash -LiteralPath $source).Hash){throw 'Verification failed'}
        if(Test-Path -LiteralPath $exe) {
            $old=Get-Item -LiteralPath $exe
            if($old.LinkType -or $old.VersionInfo.ProductName -ne 'MW2 Control'){throw 'Unexpected file in the install folder.'}
            [IO.File]::Replace($temp,$exe,$exe+'.bak')
        } else {[IO.File]::Move($temp,$exe)}
    } finally {
        if(Test-Path -LiteralPath $temp -PathType Leaf){Remove-Item -LiteralPath $temp}
    }
}
$menu=Join-Path ([Environment]::GetFolderPath('Programs')) 'MW2 Control.lnk'
$shell=New-Object -ComObject WScript.Shell
$link=$shell.CreateShortcut($menu)
if((Test-Path -LiteralPath $menu) -and $link.TargetPath -ne $exe){throw 'A different Start menu shortcut has this name.'}
$link.TargetPath=$exe
$link.WorkingDirectory=$folder
$link.Description='MW2 Control - Multiplayer (2009)'
$link.Arguments=''
$link.IconLocation=$exe+',0'
$link.Save()
Write-Output 'Installed. Choose MW2 Control from Start. Use Settings to enable sign-in startup.'
