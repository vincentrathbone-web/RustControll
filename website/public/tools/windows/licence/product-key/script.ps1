# Install and activate a Windows product key. Accepts retail, OEM, or volume (GVLK) keys.
# The key arrives in $env:RC_INPUT_PRODUCT_KEY, with or without the four dashes.
$ErrorActionPreference = 'Stop'

$raw = "$env:RC_INPUT_PRODUCT_KEY".Trim().ToUpper() -replace '\s', ''
if ($raw -match '^[A-Z0-9]{25}$') {
  $key = '{0}-{1}-{2}-{3}-{4}' -f $raw.Substring(0,5), $raw.Substring(5,5), $raw.Substring(10,5), $raw.Substring(15,5), $raw.Substring(20,5)
} elseif ($raw -match '^[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}$') {
  $key = $raw
} else {
  'RESULT fail That does not look like a product key (5 groups of 5 letters or numbers)'
  exit 1
}

"Installing the key ending in $($key.Substring(24))..."
try {
  $svc = Get-CimInstance SoftwareLicensingService
  $r = Invoke-CimMethod -InputObject $svc -MethodName InstallProductKey -Arguments @{ ProductKey = $key }
  if ($r.ReturnValue -ne 0) {
    $hex = '0x{0:X8}' -f $r.ReturnValue
    $msg = switch ($hex) {
      '0xC004F069' { 'The key is not recognised. Check the key and try again.' }
      '0xC004F025' { 'Permission denied. The tool must run as administrator.' }
      '0xC004F050' { 'The key is not valid for this Windows edition.' }
      default      { "Windows refused the key ($hex)." }
    }
    "RESULT fail $msg"
    exit 1
  }
  $null = Invoke-CimMethod -InputObject $svc -MethodName RefreshLicenseStatus
} catch {
  "RESULT fail $($_.Exception.Message)"
  exit 1
}

$win = Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationId='55c92734-d682-4d71-983e-d6ec3f16059f' AND PartialProductKey IS NOT NULL" | Select-Object -First 1
if (-not $win -or -not $key.EndsWith($win.PartialProductKey)) {
  'RESULT fail Windows did not accept the key (wrong edition, or not valid)'
  exit 1
}

'Activating with Microsoft (needs internet)...'
cscript.exe //nologo (Join-Path $env:windir 'System32\slmgr.vbs') /ato
$state = (Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationId='55c92734-d682-4d71-983e-d6ec3f16059f' AND PartialProductKey IS NOT NULL" | Select-Object -First 1).LicenseStatus
if ($state -eq 1) {
  'RESULT ok Windows is activated'
} else {
  'RESULT warn Key installed, but activation did not complete. Check the internet connection and try again, or run "Check licence status".'
}
