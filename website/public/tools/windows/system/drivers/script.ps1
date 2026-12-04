# Check drivers: problem devices, graphics drivers, waiting driver updates, maker links. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'

$problems = @(Get-CimInstance Win32_PnPEntity | Where-Object { $_.ConfigManagerErrorCode -and $_.ConfigManagerErrorCode -ne 0 -and $_.ConfigManagerErrorCode -ne 22 })
if ($problems.Count -eq 0) { 'STATUS Devices with problems=None|ok' }
foreach ($p in $problems | Select-Object -First 10) {
  $why = switch ($p.ConfigManagerErrorCode) { 28 { 'no driver installed' } 10 { 'cannot start' } 43 { 'stopped (reported a problem)' } 31 { 'driver not working' } 1 { 'not set up' } default { "problem code $($p.ConfigManagerErrorCode)" } }
  $name = if ($p.Name) { $p.Name } else { $p.PNPDeviceID }
  "STATUS Problem device=$name - $why|bad"
}
if ($problems.Count -gt 10) { "STATUS More problem devices=$($problems.Count - 10) more|bad" }

$vendors = @()
foreach ($g in Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Remote|Mirror|Virtual Display|Parsec|Meta Virtual' }) {
  if ($g.Name -match 'Microsoft Basic Display') {
    'STATUS Graphics=Microsoft Basic Display Adapter - no proper graphics driver yet|bad'
    $vendors += 'unknown'
    continue
  }
  $age = if ($g.DriverDate) { [int]((Get-Date) - $g.DriverDate).TotalDays } else { -1 }
  $tone = if ($age -lt 0) { '' } elseif ($age -gt 730) { 'warn' } else { 'ok' }
  $date = if ($g.DriverDate) { $g.DriverDate.ToString('d MMM yyyy') } else { 'unknown date' }
  "STATUS $($g.Name)=Driver $($g.DriverVersion) from $date$(if ($age -gt 730) { ' (over 2 years old)' })|$tone"
  if ($g.Name -match 'NVIDIA') { $vendors += 'nvidia' } elseif ($g.Name -match 'AMD|Radeon') { $vendors += 'amd' } elseif ($g.Name -match 'Intel') { $vendors += 'intel' }
}

'Asking Windows Update for driver updates (this can take a minute)...'
'PROGRESS 50 Asking Windows Update'
try {
  $searcher = (New-Object -ComObject Microsoft.Update.Session).CreateUpdateSearcher()
  $found = $searcher.Search("IsInstalled=0 and Type='Driver' and IsHidden=0").Updates
  if ($found.Count -eq 0) { 'STATUS Driver updates=None waiting in Windows Update|ok' }
  else {
    "STATUS Driver updates=$($found.Count) waiting in Windows Update (Settings > Windows Update > Advanced options > Optional updates)|warn"
    $titles = @(foreach ($u in $found) { $u.Title })
    foreach ($g in $titles | Group-Object | Select-Object -First 8) { "STATUS Update=$($g.Name)$(if ($g.Count -gt 1) { " (x$($g.Count))" })|warn" }
  }
} catch { 'STATUS Driver updates=Could not ask Windows Update|warn' }
'PROGRESS 100'

foreach ($v in $vendors | Select-Object -Unique) {
  switch ($v) {
    'nvidia' { 'LINK NVIDIA drivers=https://www.nvidia.com/Download/index.aspx' }
    'amd' { 'LINK AMD drivers=https://www.amd.com/en/support/download/drivers.html' }
    'intel' { 'LINK Intel driver assistant=https://www.intel.com/content/www/us/en/support/detect.html' }
  }
}
$maker = (Get-CimInstance Win32_ComputerSystem).Manufacturer
switch -Regex ($maker) {
  'Dell' { 'LINK Dell drivers=https://www.dell.com/support/home' }
  'HP|Hewlett' { 'LINK HP drivers=https://support.hp.com/drivers' }
  'Lenovo' { 'LINK Lenovo drivers=https://pcsupport.lenovo.com' }
  'ASUS' { 'LINK ASUS drivers=https://www.asus.com/support/download-center/' }
  'Acer' { 'LINK Acer drivers=https://www.acer.com/support' }
  'Microsoft' { 'LINK Surface drivers=https://support.microsoft.com/surface' }
  'Samsung' { 'LINK Samsung drivers=https://www.samsung.com/support' }
}
if ($problems.Count -or $found.Count) { 'FIX Install driver updates=system.driver-updates' }
if ($problems.Count) { "RESULT warn $($problems.Count) device(s) need a driver" }
