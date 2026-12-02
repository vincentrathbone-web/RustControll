# List removable Store apps: known stock Microsoft apps, plus any non-Microsoft Store app (often pre-installed
# by the PC maker). Prints CHOICE <package name>=<label>. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'
$known = [ordered]@{
  'Microsoft.BingNews' = 'Microsoft News'; 'Microsoft.BingWeather' = 'Weather'; 'Microsoft.BingSearch' = 'Bing Search'
  'Microsoft.GetHelp' = 'Get Help'; 'Microsoft.Getstarted' = 'Tips'; 'Microsoft.MicrosoftSolitaireCollection' = 'Solitaire Collection'
  'Microsoft.People' = 'People'; 'Microsoft.WindowsFeedbackHub' = 'Feedback Hub'; 'Microsoft.ZuneMusic' = 'Media Player (Groove)'
  'Microsoft.ZuneVideo' = 'Movies & TV'; 'Microsoft.MicrosoftOfficeHub' = 'Microsoft 365 (Office) hub app'; 'Microsoft.SkypeApp' = 'Skype'
  'Microsoft.Todos' = 'Microsoft To Do'; 'Clipchamp.Clipchamp' = 'Clipchamp'; 'Microsoft.WindowsMaps' = 'Maps'
  'Microsoft.MixedReality.Portal' = 'Mixed Reality Portal'; 'Microsoft.Microsoft3DViewer' = '3D Viewer'; 'Microsoft.YourPhone' = 'Phone Link'
  'Microsoft.GamingApp' = 'Xbox'; 'Microsoft.XboxApp' = 'Xbox Console Companion'; 'Microsoft.XboxGamingOverlay' = 'Xbox Game Bar'
  'Microsoft.WindowsAlarms' = 'Clock'; 'Microsoft.WindowsSoundRecorder' = 'Sound Recorder'; 'Microsoft.MicrosoftStickyNotes' = 'Sticky Notes'
  'Microsoft.PowerAutomateDesktop' = 'Power Automate'; 'MicrosoftCorporationII.QuickAssist' = 'Quick Assist'; 'Microsoft.549981C3F5F10' = 'Cortana'
  'MicrosoftTeams' = 'Teams (personal)'; 'MSTeams' = 'Teams'; 'Microsoft.OutlookForWindows' = 'Outlook (new)'
  'Microsoft.Windows.DevHome' = 'Dev Home'; 'MicrosoftCorporationII.MicrosoftFamily' = 'Family Safety'; 'Microsoft.Copilot' = 'Copilot'
  'microsoft.windowscommunicationsapps' = 'Mail and Calendar (old)'; 'Microsoft.MicrosoftJournal' = 'Journal'; 'Microsoft.Messaging' = 'Messaging'
  'Microsoft.OneConnect' = 'Mobile Plans'; 'Microsoft.Wallet' = 'Wallet'; 'Microsoft.Print3D' = 'Print 3D'
}
try { $pkgs = @(Get-AppxPackage -AllUsers -ErrorAction Stop) } catch { $pkgs = @(Get-AppxPackage) }
$prov = @(Get-AppxProvisionedPackage -Online)
$names = @($pkgs | Where-Object { -not $_.IsFramework -and -not $_.NonRemovable -and -not $_.IsResourcePackage } | ForEach-Object Name) + @($prov | ForEach-Object DisplayName) | Sort-Object -Unique
$out = @()
foreach ($n in $names) {
  if ($known.Contains($n)) { $out += [pscustomobject]@{ Value = $n; Label = $known[$n] } ; continue }
  $p = $pkgs | Where-Object Name -eq $n | Select-Object -First 1
  # Hardware companion apps (graphics, audio, touchpad control panels) are needed by their drivers: never offer them.
  if ($n -match 'NVIDIA|Intel|AppUp\.|AdvancedMicroDevices|AMD|Realtek|Dolby|Waves|DTS|Synaptics|ELAN|Thunderbolt|Cirrus|Conexant|Nahimic|SonicStudio|MaxxAudio') { continue }
  if ($p -and $p.SignatureKind -eq 'Store' -and $p.Publisher -notmatch 'O=Microsoft Corporation') {
    $short = ($n -split '\.', 2)[-1]
    $out += [pscustomobject]@{ Value = $n; Label = "$short (pre-installed or from the Store)" }
  }
}
foreach ($o in $out | Sort-Object Label) { "CHOICE $($o.Value)=$($o.Label)" }
"$($out.Count) removable apps found."
