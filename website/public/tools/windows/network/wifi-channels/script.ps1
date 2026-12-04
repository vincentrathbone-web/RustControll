# Check Wi-Fi channels: a fresh scan with Windows' own Wi-Fi API (works in any Windows language),
# then how crowded your channel is. Changes nothing. Windows 11 needs Location services on for Wi-Fi scans.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$m = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 }
$asTaskOp = $m | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
$asTaskAct = $m | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' } | Select-Object -First 1
function Wait-Op($op, [Type]$t) { $task = $asTaskOp.MakeGenericMethod($t).Invoke($null, @($op)); $null = $task.Wait(-1); $task.Result }
function Wait-Act($op) { $task = $asTaskAct.Invoke($null, @($op)); $null = $task.Wait(-1) }
$null = [Windows.Devices.WiFi.WiFiAdapter, Windows.System.Devices, ContentType = WindowsRuntime]
$null = [Windows.Networking.Connectivity.ConnectionProfile, Windows.Networking.Connectivity, ContentType = WindowsRuntime]

function Get-Channel([long]$khz) {
  $mhz = [int]($khz / 1000)
  if ($mhz -eq 2484) { return @(14, '2.4 GHz') }
  if ($mhz -ge 2412 -and $mhz -le 2472) { return @((($mhz - 2407) / 5), '2.4 GHz') }
  if ($mhz -ge 5160 -and $mhz -le 5885) { return @((($mhz - 5000) / 5), '5 GHz') }
  if ($mhz -ge 5955 -and $mhz -le 7115) { return @((($mhz - 5950) / 5), '6 GHz') }
  return @(0, "$mhz MHz")
}
function Get-Quality([double]$rssi) { if ($rssi -ge -67) { 'good' } elseif ($rssi -ge -75) { 'fair' } else { 'weak' } }

$access = Wait-Op ([Windows.Devices.WiFi.WiFiAdapter]::RequestAccessAsync()) ([Windows.Devices.WiFi.WiFiAccessStatus])
if ("$access" -ne 'Allowed') {
  'STATUS Wi-Fi scan=Blocked by Windows privacy settings|bad'
  'Turn on Settings > Privacy & security > Location > Location services, and "Let desktop apps access your location". Then run this again.'
  'RESULT fail Windows blocked the Wi-Fi scan (Location services are off)'
  exit 1
}
$adapters = @(Wait-Op ([Windows.Devices.WiFi.WiFiAdapter]::FindAllAdaptersAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.WiFi.WiFiAdapter]]))
if ($adapters.Count -eq 0) { 'STATUS Wi-Fi=This PC has no Wi-Fi adapter|bad'; 'RESULT fail No Wi-Fi adapter'; exit 1 }
$a = $adapters[0]
'Scanning...'
Wait-Act ($a.ScanAsync())

$nets = @(foreach ($n in $a.NetworkReport.AvailableNetworks) {
  $c = Get-Channel $n.ChannelCenterFrequencyInKilohertz
  [pscustomobject]@{ Ssid = $(if ($n.Ssid) { $n.Ssid } else { '(hidden network)' }); Bssid = $n.Bssid; Rssi = $n.NetworkRssiInDecibelMilliwatts; Channel = [int]$c[0]; Band = $c[1] }
})

# Which network are we on? SSID from the connected profile; BSSID from netsh if it shows one.
$mySsid = $null
try {
  $prof = Wait-Op ($a.NetworkAdapter.GetConnectedProfileAsync()) ([Windows.Networking.Connectivity.ConnectionProfile])
  if ($prof -and $prof.IsWlanConnectionProfile) { $mySsid = $prof.WlanConnectionProfileDetails.GetConnectedSsid() }
} catch { }
$myBssid = $null
$w = netsh.exe wlan show interfaces | Out-String
if ($w -match '(?m)BSSID\s*:\s*([0-9a-fA-F]{2}(:[0-9a-fA-F]{2}){5})') { $myBssid = $matches[1].ToLower() }
$mine = $nets | Where-Object { $_.Bssid -eq $myBssid } | Select-Object -First 1
if (-not $mine -and $mySsid) { $mine = $nets | Where-Object Ssid -eq $mySsid | Sort-Object Rssi -Descending | Select-Object -First 1 }

$by = $nets | Group-Object Band
"STATUS Networks nearby=$($nets.Count) ($(($by | Sort-Object Name | ForEach-Object { "$($_.Count) on $($_.Name)" }) -join ', '))"
if ($mine) {
  $q = Get-Quality $mine.Rssi
  $tone = @{ good = 'ok'; fair = 'warn'; weak = 'bad' }[$q]
  "STATUS Your Wi-Fi=$($mine.Ssid) - channel $($mine.Channel) ($($mine.Band)) - signal $q ($($mine.Rssi) dBm)|$tone"
  $others = @($nets | Where-Object { $_.Band -eq $mine.Band -and $_.Ssid -ne $mine.Ssid })
  $same = @($others | Where-Object Channel -eq $mine.Channel)
  $strongSame = @($same | Where-Object Rssi -ge -80)
  $tone = if ($strongSame.Count -ge 3) { 'bad' } elseif ($strongSame.Count -ge 1) { 'warn' } else { 'ok' }
  if ($q -ne 'good') { 'FIX Run a speed test=network.speed-test' }
  "STATUS On your channel=$($same.Count) other network$(if ($same.Count -ne 1) { 's' })$(if ($same.Count) { " ($($strongSame.Count) strong)" })|$tone"
  if ($mine.Band -eq '2.4 GHz') {
    $near = @($others | Where-Object { $_.Channel -ne $mine.Channel -and [math]::Abs($_.Channel - $mine.Channel) -le 4 -and $_.Rssi -ge -80 })
    $tone = if ($near.Count -ge 3) { 'bad' } elseif ($near.Count -ge 1) { 'warn' } else { 'ok' }
    "STATUS Overlapping channels=$($near.Count) strong network$(if ($near.Count -ne 1) { 's' }) within 4 channels|$tone"
  }
} else {
  'STATUS Your Wi-Fi=Not connected to Wi-Fi|warn'
}

# Least busy of 1, 6 and 11: add up how strongly each network overlaps (within 4 channels).
$two = @($nets | Where-Object Band -eq '2.4 GHz' | Where-Object { -not $mine -or $_.Ssid -ne $mine.Ssid })
if ($two.Count -or ($mine -and $mine.Band -eq '2.4 GHz')) {
  $score = @{}
  foreach ($c in 1, 6, 11) { $score[$c] = ($two | Where-Object { [math]::Abs($_.Channel - $c) -le 4 } | ForEach-Object { [math]::Pow(10, ($_.Rssi + 100) / 20) } | Measure-Object -Sum).Sum }
  $best = (1, 6, 11 | Sort-Object { $score[$_] } | Select-Object -First 1)
  $note = if ($mine -and $mine.Band -eq '2.4 GHz' -and $mine.Channel -eq $best) { ' (you are already on it)' } elseif ($mine -and $mine.Band -ne '2.4 GHz') { ' (only matters for 2.4 GHz)' } else { ' (change it in the router settings)' }
  "STATUS Least busy 2.4 GHz channel=$best$note"
}

foreach ($g in $nets | Sort-Object Band, Channel | Group-Object Band, Channel) {
  $first = $g.Group[0]
  $names = ($g.Group | Sort-Object Rssi -Descending | ForEach-Object {
    $tag = if ($mine -and $_.Bssid -eq $mine.Bssid) { ' (yours)' } else { '' }
    "$($_.Ssid) $($_.Rssi)$tag"
  }) -join ', '
  "STATUS Channel $($first.Channel) ($($first.Band))=$names"
}
