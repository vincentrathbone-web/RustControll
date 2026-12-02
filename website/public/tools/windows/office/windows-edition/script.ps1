# Change Windows edition (for example Home to Pro) with a key the customer bought, using Windows' own changepk.
$ErrorActionPreference = 'Stop'
$key = "$env:RC_INPUT_PRODUCT_KEY".Trim().ToUpper()
if ($key -notmatch '^([A-Z0-9]{5}-){4}[A-Z0-9]{5}$') { 'RESULT fail That does not look like a product key (5 groups of 5)'; exit 1 }

$current = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').EditionID
"This PC runs: $current"
'Editions this PC can move to:'
$targets = @(dism.exe /Online /English /Get-TargetEditions | Select-String 'Target Edition\s*:\s*(\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value })
if ($targets.Count -eq 0) { '  (none listed)'; 'RESULT fail This PC cannot change edition this way'; exit 1 }
$targets | ForEach-Object { "  $_" }

"Upgrading with the key ending in $($key.Substring(24)). Windows restarts by itself when it is ready..."
'REBOOT'
$p = Start-Process -FilePath (Join-Path $env:windir 'System32\changepk.exe') -ArgumentList '/ProductKey', $key -Wait -PassThru
if ($p.ExitCode -ne 0) { "RESULT fail Windows did not accept the key for an upgrade (code $($p.ExitCode))"; exit 1 }
'RESULT ok The upgrade has started. Windows restarts to finish.'
