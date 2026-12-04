# Check licence status: reads the Windows and Office licences. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'
$WinApp = '55c92734-d682-4d71-983e-d6ec3f16059f'
$OfficeApp = '0ff1ce15-a989-479d-af46-f275c6370663'

function Get-StatusText([int]$s) {
  switch ($s) {
    0 { 'Not activated' } 1 { 'Activated' } 2 { 'Grace period' } 3 { 'Grace period (hardware changed)' }
    4 { 'Not genuine (grace period)' } 5 { 'Not activated (notification mode)' } 6 { 'Extended grace period' }
    default { 'Unknown' }
  }
}

$os = Get-CimInstance Win32_OperatingSystem
"Windows: $($os.Caption) $($os.Version)"

$win = Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationId='$WinApp' AND PartialProductKey IS NOT NULL" | Select-Object -First 1
if ($win) {
  $state = Get-StatusText $win.LicenseStatus
  $channel = if ($win.Description -match 'RETAIL') { 'Retail' } elseif ($win.Description -match 'OEM') { 'OEM (from the PC maker)' } elseif ($win.Description -match 'VOLUME') { 'Volume' } else { $win.ProductKeyChannel }
  $tone = if ($win.LicenseStatus -eq 1) { 'ok' } elseif ($win.LicenseStatus -in 2, 3, 6) { 'warn' } else { 'bad' }
  "STATUS Windows=$state - $($os.Caption -replace '^Microsoft ', '')|$tone"
  "STATUS Licence type=$channel - key ends in $($win.PartialProductKey)"
  if ($win.LicenseStatus -ne 1 -and $win.GracePeriodRemaining -gt 0) {
    "STATUS Time left=$([math]::Round($win.GracePeriodRemaining / 1440)) days|warn"
  }
} else {
  "STATUS Windows=No product key installed|bad"
}

$svc = Get-CimInstance SoftwareLicensingService
if ($svc.OA3xOriginalProductKey) {
  "STATUS Built-in key=Yes, this PC has a key from its maker|ok"
} else {
  "STATUS Built-in key=None in this PC's firmware"
}

# Ways to fix it (legitimate only: the PC's own key or the customer's own key).
if (-not $win -or $win.LicenseStatus -ne 1) {
  if ($svc.OA3xOriginalProductKey) { "FIX Activate with this PC's own key=licence.firmware-key" }
  "FIX Enter a product key=licence.product-key"
  "LINK Activation help from Microsoft=https://support.microsoft.com/windows/activate-windows-c39005d4-95ee-b91e-b399-2820fda32227"
}

# Office: Microsoft 365 subscriptions (signed in) and perpetual licences (product keys).
$c2r = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration'
$office = Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationId='$OfficeApp' AND PartialProductKey IS NOT NULL"
$activeOffice = $office | Where-Object { $_.LicenseStatus -eq 1 } | Select-Object -First 1
$next = Get-Item 'HKCU:\Software\Microsoft\Office\16.0\Common\Licensing\LicensingNext'
$hasSub = $next -and ($next.Property | Where-Object { $_ -match 'o365|365' })

if ($c2r) { "Office installed: $($c2r.ProductReleaseIds) ($($c2r.VersionToReport))" }
if ($activeOffice) {
  "STATUS Office=Licensed - $($activeOffice.Name -replace ',.*$', '')|ok"
} elseif ($hasSub) {
  "STATUS Office=Microsoft 365 subscription (signed in)|ok"
} elseif ($office) {
  "STATUS Office=$(Get-StatusText ($office | Select-Object -First 1).LicenseStatus)|bad"
  "FIX Change Office edition (with a product key)=office.office-edition"
  "LINK Sign in to Microsoft 365=https://www.office.com/"
} elseif ($c2r) {
  "STATUS Office=Installed, no licence found yet (sign in to activate)|warn"
  "LINK Sign in to Microsoft 365=https://www.office.com/"
} else {
  "STATUS Office=Not installed"
}
if ($c2r) { "STATUS Office apps=$($c2r.ProductReleaseIds -replace ',', ', ')" }
