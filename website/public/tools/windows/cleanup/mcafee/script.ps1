# Remove McAfee with McAfee's own Consumer Product Removal tool (MCPR), downloaded from McAfee.
# MCPR is interactive by design (licence, a code to type); the person on screen clicks through it.
$ErrorActionPreference = 'Stop'
$keys = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*'
function Get-McAfee {
  @(Get-ItemProperty $keys -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -and ($_.Publisher -match 'McAfee' -or $_.DisplayName -match 'McAfee') } | ForEach-Object DisplayName | Sort-Object -Unique)
}
$apps = Get-McAfee
$store = @(Get-AppxPackage -AllUsers -ErrorAction SilentlyContinue | Where-Object { $_.Name -match 'McAfee' -or $_.Publisher -match 'McAfee' })
if ($apps.Count -eq 0 -and $store.Count -eq 0) { 'No McAfee programs or apps found.'; 'RESULT ok McAfee is not installed'; exit 0 }
'Found:'
$apps | ForEach-Object { "  $_" }
$store | ForEach-Object { "  $($_.Name) (Store app)" }

foreach ($p in $store) {
  try { Remove-AppxPackage -Package $p.PackageFullName -AllUsers -ErrorAction Stop; "Removed Store app $($p.Name)" }
  catch { "Could not remove $($p.Name): $($_.Exception.Message)" }
}
Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Where-Object DisplayName -match 'McAfee' | ForEach-Object {
  try { $null = Remove-AppxProvisionedPackage -Online -PackageName $_.PackageName -ErrorAction Stop; "Stopped $($_.DisplayName) coming back for new users" } catch { }
}

if ($apps.Count) {
  $dir = Join-Path $env:TEMP "rc-mcpr-$(Get-Date -Format yyyyMMddHHmmss)"
  New-Item -ItemType Directory -Path $dir | Out-Null
  $exe = Join-Path $dir 'MCPR.exe'
  'Downloading McAfee''s removal tool (MCPR) from McAfee...'
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  Invoke-WebRequest 'https://download.mcafee.com/molbin/iss-loc/SupportTools/MCPR/MCPR.exe' -OutFile $exe -UseBasicParsing
  $sig = Get-AuthenticodeSignature $exe
  if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'McAfee') {
    'RESULT fail The download is not signed by McAfee. Stopped.'
    exit 1
  }
  "Signed by McAfee: OK ($($sig.SignerCertificate.Subject -replace ',.*$', ''))"
  'MCPR opens now. Click Next, Agree, type the code it shows, and wait for "Removal Complete". Then close it.'
  Start-Process -FilePath $exe -WorkingDirectory $dir -Wait
  Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}

$left = Get-McAfee
'REBOOT'
if ($left.Count) {
  'Still listed (some go only after the restart):'
  $left | ForEach-Object { "  $_" }
  'RESULT warn Restart the PC, then run this again if McAfee is still listed'
} else {
  'RESULT ok McAfee is removed. Restart the PC, then run "Check Windows Defender".'
}
