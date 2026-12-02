# Activate Windows with a product key the customer bought. The key arrives in $env:RC_INPUT_PRODUCT_KEY.
$ErrorActionPreference = 'Stop'
$slmgr = Join-Path $env:windir 'System32\slmgr.vbs'
function Get-WindowsLicence {
  Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationId='55c92734-d682-4d71-983e-d6ec3f16059f' AND PartialProductKey IS NOT NULL" | Select-Object -First 1
}

$key = "$env:RC_INPUT_PRODUCT_KEY".Trim().ToUpper()
if ($key -notmatch '^([A-Z0-9]{5}-){4}[A-Z0-9]{5}$') {
  'RESULT fail That does not look like a product key (5 groups of 5)'
  exit 1
}

"Installing the key ending in $($key.Substring(24))..."
cscript.exe //nologo $slmgr /ipk $key
$win = Get-WindowsLicence
if (-not $win -or -not $key.EndsWith($win.PartialProductKey)) {
  'RESULT fail Windows did not accept the key (wrong edition, or not valid)'
  exit 1
}

'Activating with Microsoft (needs internet)...'
cscript.exe //nologo $slmgr /ato
if ((Get-WindowsLicence).LicenseStatus -ne 1) {
  'RESULT fail Activation failed - check the key and the internet connection'
  exit 1
}
'RESULT ok Windows is activated'
