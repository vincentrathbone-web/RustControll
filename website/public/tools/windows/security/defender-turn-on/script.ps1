# Turn on all Defender protections (not Controlled folder access, which can block apps), the firewall,
# and update the virus definitions. Tamper protection cannot be set by a script; Windows blocks that on purpose.
$ErrorActionPreference = 'Stop'
$s = Get-MpComputerStatus
if ($s.AMRunningMode -ne 'Normal') {
  "Defender is in '$($s.AMRunningMode)' mode because another antivirus is in charge."
  'Remove the other antivirus first (for example with "Remove McAfee"), restart, then run this again.'
  'RESULT warn Another antivirus is in charge, nothing changed'
  exit 0
}

$settings = [ordered]@{
  'Real-time protection'               = @{ DisableRealtimeMonitoring = $false }
  'Behaviour monitoring'               = @{ DisableBehaviorMonitoring = $false }
  'Downloads and attachments scanning' = @{ DisableIOAVProtection = $false }
  'Script scanning'                    = @{ DisableScriptScanning = $false }
  'Cloud protection'                   = @{ MAPSReporting = 2 }
  'Automatic sample sending (safe)'    = @{ SubmitSamplesConsent = 1 }
  'Unwanted apps blocking (PUA)'       = @{ PUAProtection = 1 }
  'Network protection'                 = @{ EnableNetworkProtection = 1 }
}
$failed = 0
foreach ($name in $settings.Keys) {
  $args1 = $settings[$name]
  try { Set-MpPreference @args1 -ErrorAction Stop; "On:  $name" }
  catch { "Could not change $name : $($_.Exception.Message)"; $failed++ }
}

'Turning on the firewall for Domain, Private and Public networks...'
try { Set-NetFirewallProfile -Profile Domain, Private, Public -Enabled True -ErrorAction Stop; 'On:  Firewall' }
catch { "Could not turn on the firewall: $($_.Exception.Message)"; $failed++ }

'Updating virus definitions (needs internet)...'
try { Update-MpSignature -ErrorAction Stop; 'Definitions updated.' }
catch { "Could not update definitions: $($_.Exception.Message)"; $failed++ }

$s = Get-MpComputerStatus
if (-not $s.IsTamperProtected) { 'Tamper protection is off. Turn it on by hand: Windows Security > Virus & threat protection > Manage settings.' }
if ($failed) { "RESULT warn $failed setting(s) could not be changed. Tamper protection or a company policy may be blocking them." }
elseif (-not $s.IsTamperProtected) { 'RESULT warn Protections are on. Turn on Tamper protection by hand.' }
else { 'RESULT ok All protections are on' }
