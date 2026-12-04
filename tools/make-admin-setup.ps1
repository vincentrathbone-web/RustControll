# Makes the admin app's setup (RustControllAdmin-Setup.exe) with NSIS.
# Run from the repo root:
#   pwsh tools/make-admin-setup.ps1 -Exe D:\Tools\rc-release-0.6.1\RustControllAdmin.exe -Version 0.6.1 -Out D:\Tools\rc-release-0.6.1
# Then sign the release with the setup as the admin file (see handover.md, "How to make a release").
# Quiet install: RustControllAdmin-Setup.exe /S   Quiet uninstall: "<install dir>\Uninstall.exe" /S
param(
    [Parameter(Mandatory)] [string]$Exe,
    [Parameter(Mandatory)] [string]$Version,
    [Parameter(Mandatory)] [string]$Out,
    [string]$MakeNsis = 'D:\Dev\toolshed\nsis\makensis.exe'
)
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $MakeNsis)) {
    $found = Get-Command makensis.exe -ErrorAction SilentlyContinue
    if (-not $found) { throw "makensis.exe not found (install NSIS 3 or pass -MakeNsis)." }
    $MakeNsis = $found.Source
}
$Version = $Version.TrimStart('v')
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must look like 0.6.1." }

New-Item -ItemType Directory -Force $Out | Out-Null
$setup = Join-Path (Resolve-Path $Out) 'RustControllAdmin-Setup.exe'
$src = (Resolve-Path -LiteralPath $Exe).Path
$icon = (Resolve-Path 'res/icon.ico').Path
$nsi = (Resolve-Path 'tools/admin-setup/admin-setup.nsi').Path

& $MakeNsis /V2 "/DVERSION=$Version" "/DSRC=$src" "/DOUT=$setup" "/DICON=$icon" $nsi
if ($LASTEXITCODE -ne 0) { throw "makensis failed ($LASTEXITCODE)." }
"Made $setup"
