# Builds dist/JFP-Setup.exe from dist/JFP.exe with a pinned Inno Setup.
param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path $PSScriptRoot
$url = 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe'
$sha = '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0'
$tools = Join-Path ([IO.Path]::GetTempPath()) 'jfp-innosetup-7.1.1'
$iscc = Join-Path $tools 'ISCC.exe'
if (-not (Test-Path $iscc)) {
  $exe = "$tools-setup.exe"
  Invoke-WebRequest $url -OutFile $exe
  $got = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $sha) { throw "Inno Setup checksum mismatch: $got" }
  Start-Process $exe -Wait -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/PORTABLE=1', "/DIR=`"$tools`""
  if (-not (Test-Path $iscc)) { throw 'Inno Setup did not install' }
}
& $iscc "/DAppVersion=$Version" "$root\installer\jfp.iss"
if ($LASTEXITCODE) { throw "ISCC failed with $LASTEXITCODE" }
'{0}: {1:N1} MB' -f 'JFP-Setup.exe', ((Get-Item "$root\dist\JFP-Setup.exe").Length / 1MB)
