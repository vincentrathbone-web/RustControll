# Check Windows Defender: antivirus in use, each protection, definitions, firewall. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'
function Show-Row([string]$label, [bool]$on, [string]$onText = 'On', [string]$offText = 'Off', [string]$offTone = 'bad') {
  if ($on) { "STATUS $label=$onText|ok" } else { "STATUS $label=$offText|$offTone" }
}

# Which antivirus does Windows Security list? Bit 0x1000 of productState = turned on.
$others = @(Get-CimInstance -Namespace root/SecurityCenter2 AntiVirusProduct | Where-Object { $_.displayName -notmatch 'Windows Defender|Microsoft Defender' -and ($_.productState -band 0x1000) })
$s = Get-MpComputerStatus
if (-not $s) {
  'STATUS Defender=Could not read Defender (is it removed or blocked?)|bad'
  foreach ($o in $others) { "STATUS Other antivirus=$($o.displayName) is on|warn" }
  'RESULT fail Could not read Windows Defender'
  exit 1
}
"Defender engine $($s.AMEngineVersion), product $($s.AMProductVersion), mode $($s.AMRunningMode)"
if ($others.Count) {
  "STATUS Other antivirus=$(($others | ForEach-Object displayName) -join ', ') is on|warn"
}
if ($s.AMRunningMode -ne 'Normal') {
  "STATUS Defender=$($s.AMRunningMode) (another antivirus is in charge)|warn"
} else {
  Show-Row 'Defender' $s.AntivirusEnabled 'Active' 'Turned off'
}
Show-Row 'Real-time protection' $s.RealTimeProtectionEnabled
$p = Get-MpPreference
Show-Row 'Cloud protection' ($p.MAPSReporting -gt 0)
Show-Row 'Automatic sample sending' ($p.SubmitSamplesConsent -in 1, 3) 'On' 'Off' 'warn'
Show-Row 'Tamper protection' $s.IsTamperProtected 'On' 'Off (turn it on in Windows Security)'
Show-Row 'Behaviour monitoring' $s.BehaviorMonitorEnabled
Show-Row 'Downloads and attachments scanning' $s.IoavProtectionEnabled
Show-Row 'Unwanted apps blocking (PUA)' ($p.PUAProtection -eq 1) 'On' 'Off' 'warn'
Show-Row 'Network protection' ($p.EnableNetworkProtection -eq 1) 'On' 'Off' 'warn'
$cfa = switch ($p.EnableControlledFolderAccess) { 1 { 'On' } 2 { 'Audit only' } default { 'Off (optional; it can block some apps)' } }
"STATUS Ransomware folder protection=$cfa"

$age = $s.AntivirusSignatureAge
$tone = if ($age -le 2) { 'ok' } elseif ($age -le 7) { 'warn' } else { 'bad' }
$when = if ($age -eq 0) { 'today' } elseif ($age -eq 1) { 'yesterday' } else { "$age days ago" }
"STATUS Virus definitions=Updated $when ($($s.AntivirusSignatureVersion))|$tone"
if ($s.QuickScanAge -ge 0 -and $s.QuickScanAge -lt 4000) {
  $tone = if ($s.QuickScanAge -le 7) { 'ok' } else { 'warn' }
  "STATUS Last quick scan=$(if ($s.QuickScanAge -eq 0) { 'Today' } else { "$($s.QuickScanAge) days ago" })|$tone"
} else { 'STATUS Last quick scan=Never|warn' }

$fw = @(Get-NetFirewallProfile)
$offFw = @($fw | Where-Object { -not $_.Enabled } | ForEach-Object Name)
if ($fw.Count -eq 0) { 'STATUS Firewall=Could not read|warn' }
elseif ($offFw.Count) { "STATUS Firewall=Off for: $($offFw -join ', ')|bad" }
else { 'STATUS Firewall=On for all networks|ok' }

$threats = @(Get-MpThreatDetection | Where-Object { $_.InitialDetectionTime -gt (Get-Date).AddDays(-30) })
if ($threats.Count) { "STATUS Threats found (30 days)=$($threats.Count)|warn" } else { 'STATUS Threats found (30 days)=None|ok' }

# Ways to fix what was found (only when Defender is the antivirus in charge).
$weak = (-not $s.AntivirusEnabled) -or (-not $s.RealTimeProtectionEnabled) -or ($p.MAPSReporting -eq 0) -or
  (-not $s.BehaviorMonitorEnabled) -or (-not $s.IoavProtectionEnabled) -or ($p.PUAProtection -ne 1) -or
  ($age -gt 2) -or $offFw.Count
if ($s.AMRunningMode -eq 'Normal' -and $weak) { 'FIX Turn on all Defender protections=security.defender-turn-on' }
if ($age -gt 7) { 'FIX Install Windows updates=system.windows-updates' }
