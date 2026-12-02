# Activate Windows with the product key the PC maker stored in the firmware (OA3 / MSDM).
$ErrorActionPreference = 'Stop'
$slmgr = Join-Path $env:windir 'System32\slmgr.vbs'
function Get-WindowsLicence {
  Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationId='55c92734-d682-4d71-983e-d6ec3f16059f' AND PartialProductKey IS NOT NULL" | Select-Object -First 1
}

$key = (Get-CimInstance SoftwareLicensingService).OA3xOriginalProductKey
if (-not $key) {
  'This PC has no built-in Windows key. Use "Enter a product key" instead.'
  'RESULT fail No built-in key on this PC'
  exit 1
}
"Built-in key found (ends in $($key.Substring($key.Length - 5)))."

$win = Get-WindowsLicence
if ($win -and $win.LicenseStatus -eq 1 -and $key.EndsWith($win.PartialProductKey)) {
  'Windows is already activated with this key. Nothing to do.'
  'RESULT ok Already activated'
  exit 0
}

'Installing the key...'
cscript.exe //nologo $slmgr /ipk $key
$win = Get-WindowsLicence
if (-not $win -or -not $key.EndsWith($win.PartialProductKey)) {
  'RESULT fail Windows did not accept the key (it may be for a different edition)'
  exit 1
}

'Activating with Microsoft (needs internet)...'
cscript.exe //nologo $slmgr /ato
if ((Get-WindowsLicence).LicenseStatus -ne 1) {
  'RESULT fail Activation failed - check the internet connection and try again'
  exit 1
}
'RESULT ok Windows is activated'
