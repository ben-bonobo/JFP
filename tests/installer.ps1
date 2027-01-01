# Installs silently, checks what Windows sees, runs the installed copy, uninstalls, checks nothing is left.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$app = "$env:LOCALAPPDATA\Programs\JFP\JFP.exe"
$lnk = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\JFP.lnk"
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\JFP_is1'
function Check($what, $ok) { if (-not $ok) { throw "FAILED: $what" }; "ok  $what" }

# Someone else owns .mkv before JFP comes.
New-Item 'HKCU:\Software\Classes\.mkv' -Force | Set-ItemProperty -Name '(default)' -Value 'Other.Player'
function Default($ext) { (Get-Item "HKCU:\Software\Classes\$ext" -ErrorAction Ignore).GetValue('') }

$p = Start-Process $Setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$env:TEMP\jfp-setup.log`"" -PassThru -Wait
if ($p.ExitCode) { Get-Content "$env:TEMP\jfp-setup.log" -Tail 60; throw "Setup exit code $($p.ExitCode)" }
Check 'program installed for this user' (Test-Path $app)
Check 'version is stamped on the exe' ((Get-Item $app).VersionInfo.ProductVersion -like "$Version*")
Check 'Start menu shortcut' (Test-Path $lnk)
Check 'listed in Windows apps' ((Get-ItemProperty $uninstall).DisplayVersion -eq $Version)
Check 'engine prepared' (Get-ChildItem "$env:LOCALAPPDATA\JFP\engine" -Recurse -Filter libmpv-2.dll)
Check 'offered for .mkv' ((Get-Item 'HKCU:\Software\Classes\.mkv\OpenWithProgids').Property -contains 'JFP.Media')
Check 'opens .mkv and .flac' ((Default '.mkv') -eq 'JFP.Media' -and (Default '.flac') -eq 'JFP.Media')
Check 'leaves .ts alone' ((Default '.ts') -ne 'JFP.Media')
Check 'offered as a default app' ((Get-ItemProperty 'HKCU:\Software\RegisteredApplications').JFP)
Check 'open command points at it' ((Get-ItemProperty 'HKCU:\Software\Classes\JFP.Media\shell\open\command').'(default)' -eq "`"$app`" `"%1`"")
$p = Start-Process $app -ArgumentList '--script', '"wait 1; expect idle-active == true; quit"' -PassThru -Wait
Check 'installed copy starts' ($p.ExitCode -eq 0)

$p = Start-Process "$env:LOCALAPPDATA\Programs\JFP\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
for ($i = 0; (Test-Path $app) -and $i -lt 40; $i++) { Start-Sleep -Milliseconds 250 }
Check 'program removed' (-not (Test-Path $app))
Check 'shortcut removed' (-not (Test-Path $lnk))
Check 'file types removed' (-not (Test-Path 'HKCU:\Software\Classes\JFP.Media'))
Check '.mkv is back with its old player' ((Default '.mkv') -eq 'Other.Player')
Check 'no default left behind' (-not (Default '.flac'))
Check 'app entry removed' (-not (Test-Path $uninstall))
Check 'engine removed' (-not (Test-Path "$env:LOCALAPPDATA\JFP\engine"))
