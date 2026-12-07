# One-time, optional admin installation of the reviewed helper script only.
$ErrorActionPreference = 'Stop'
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Run this optional installer in an administrator PowerShell.' }
$base = [Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFiles)
if (-not $base) { throw 'Program Files not found.' }
$dir = Join-Path $base 'DIsRust Network Recovery'
if (Test-Path -LiteralPath $dir) { throw 'Recovery directory exists. Inspect/remove the old helper manually before reinstalling.' }
$source = Join-Path $PSScriptRoot 'Start-DiscordRecovery.ps1'
if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw 'Missing reviewed helper source.' }
$null = New-Item -ItemType Directory -Path $dir
Copy-Item -LiteralPath $source -Destination (Join-Path $dir 'Start-DiscordRecovery.ps1')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Flowseal-LICENSE.txt') -Destination (Join-Path $dir 'Flowseal-LICENSE.txt')
Write-Host "Installed the optional script in $dir. No driver or service was installed."
