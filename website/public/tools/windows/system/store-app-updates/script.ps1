# Update Store apps: starts the Microsoft Store's own update scan for all apps (Windows' app
# management interface; needs admin rights). The Store then updates them in the background.
$ErrorActionPreference = 'Stop'
'PROGRESS 20 Asking the Microsoft Store for app updates'
try {
  $app = Get-CimInstance -Namespace 'root\cimv2\mdm\dmmap' -ClassName 'MDM_EnterpriseModernAppManagement_AppManagement01'
  $r = $app | Invoke-CimMethod -MethodName UpdateScanMethod
  'PROGRESS 100'
  if ($r.ReturnValue -eq 0) {
    'The Store is now updating your apps in the background. Open Microsoft Store > Library to see the progress.'
    'RESULT ok Store app updates started'
  } else {
    "The Store answered with code $($r.ReturnValue)."
    'RESULT warn The Store did not start the updates; open Microsoft Store > Library > Get updates'
  }
} catch {
  "Could not reach the Store's update service: $($_.Exception.Message)"
  'RESULT fail Could not start Store app updates; open Microsoft Store > Library > Get updates'
  exit 1
}
