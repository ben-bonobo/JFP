# Downloads the pinned libmpv build into engine/. Run once before building on Windows.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path $PSScriptRoot
$lock = @{}
Get-Content "$PSScriptRoot/engine.lock" | Where-Object { $_ -match '^(\w+)=(.+)$' } | ForEach-Object { $lock[$Matches[1]] = $Matches[2] }
New-Item -ItemType Directory -Force "$root/engine" | Out-Null
$zip = "$root/engine/libmpv.zip"
Invoke-WebRequest $lock.url -OutFile $zip
$got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
if ($got -ne $lock.sha256) { throw "Checksum mismatch: expected $($lock.sha256), got $got" }
Expand-Archive $zip "$root/engine/unpacked" -Force
Move-Item "$root/engine/unpacked/libmpv-2.dll" "$root/engine/libmpv-2.dll" -Force
Write-Host "Engine ready: engine/libmpv-2.dll"
