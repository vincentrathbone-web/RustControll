# Check for Windows updates: asks Windows Update which updates are waiting. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'

'PROGRESS 10 Asking Windows Update (this can take a minute)'
try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $searcher = $session.CreateUpdateSearcher()
  $res = $searcher.Search('IsInstalled=0 and IsHidden=0')
} catch {
  'STATUS Windows Update=Did not answer|bad'
  "Windows Update error: $($_.Exception.Message)"
  'FIX Reset Windows Update=repair.windows-update-reset'
  'RESULT fail Windows Update did not answer'
  exit 1
}
'PROGRESS 80'

# Type 1 = software (Windows, Office, Defender definitions), 2 = driver.
$soft = @(); $drv = @()
foreach ($u in $res.Updates) { if ($u.Type -eq 2) { $drv += $u } else { $soft += $u } }

if ($soft.Count -eq 0) { 'STATUS Windows updates=None waiting|ok' }
else {
  $security = @($soft | Where-Object { $_.MsrcSeverity }).Count
  "STATUS Windows updates=$($soft.Count) waiting$(if ($security) { " ($security security)" })|$(if ($security) { 'bad' } else { 'warn' })"
  foreach ($u in $soft | Select-Object -First 10) { "STATUS Update=$($u.Title)|warn" }
  if ($soft.Count -gt 10) { "STATUS More updates=$($soft.Count - 10) more|warn" }
}
if ($drv.Count -eq 0) { 'STATUS Driver updates=None waiting|ok' }
else { "STATUS Driver updates=$($drv.Count) waiting|warn" }

# Updates already installed that wait for a restart.
$restart = (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired') -or
  (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending')
if ($restart) { 'STATUS Restart needed=Yes, to finish updates already installed|warn' }
else { 'STATUS Restart needed=No|ok' }

try {
  $last = $searcher.QueryHistory(0, 1) | Select-Object -First 1
  if ($last) { "STATUS Last update installed=$($last.Date.ToLocalTime().ToString('d MMM yyyy'))" }
} catch { }
'PROGRESS 100'

# Ways to fix what was found.
if ($soft.Count) { 'FIX Install Windows updates=system.windows-updates' }
if ($drv.Count) { 'FIX Install driver updates=system.driver-updates' }
if ($restart) { 'REBOOT' }
if ($soft.Count -or $drv.Count) { "RESULT warn $($soft.Count + $drv.Count) update(s) waiting" }
else { 'RESULT ok This PC is up to date' }
