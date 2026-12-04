# Wi-Fi and internet speed test: link details, then delay, download and upload against Cloudflare's
# public speed test (speed.cloudflare.com). Uses about 35 MB of data. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

# Link: Wi-Fi details from netsh (labels are English; rows are skipped if they don't match).
$up = @(Get-NetAdapter -Physical | Where-Object Status -eq 'Up')
foreach ($a in $up) {
  if ($a.MediaType -match '802\.11' -or $a.InterfaceDescription -match 'Wi-?Fi|Wireless|WLAN') {
    $w = netsh.exe wlan show interfaces | Out-String
    $ssid = if ($w -match '(?m)^\s*SSID\s*:\s*(.+)$') { $matches[1].Trim() }
    $sig = if ($w -match '(?m)^\s*Signal\s*:\s*(\d+)%') { [int]$matches[1] }
    $rx = if ($w -match '(?m)^\s*Receive rate \(Mbps\)\s*:\s*([\d.]+)') { $matches[1] }
    $band = if ($w -match '(?m)^\s*Band\s*:\s*(.+)$') { $matches[1].Trim() }
    $ch = if ($w -match '(?m)^\s*Channel\s*:\s*(\d+)') { $matches[1] }
    "STATUS Wi-Fi network=$ssid$(if ($band) { " - $band" })$(if ($ch) { ", channel $ch" })"
    if ($sig) {
      $tone = if ($sig -ge 70) { 'ok' } elseif ($sig -ge 45) { 'warn' } else { 'bad' }
      "STATUS Wi-Fi signal=$sig%$(if ($sig -lt 45) { ' (weak: move closer to the router)' })|$tone"
    }
    if ($rx) { "STATUS Wi-Fi link speed=$rx Mbps" }
  } else {
    "STATUS Cable link=$($a.Name) - $($a.LinkSpeed)|ok"
  }
}
if ($up.Count -eq 0) { 'STATUS Connection=Not connected|bad'; 'FIX Reset the network=network.reset'; 'RESULT fail Not connected to any network'; exit 1 }

$base = 'https://speed.cloudflare.com'
$wc = New-Object Net.WebClient
function Measure-Ms([scriptblock]$b) { $sw = [Diagnostics.Stopwatch]::StartNew(); & $b; $sw.Stop(); $sw.Elapsed.TotalMilliseconds }

'PROGRESS 10 Measuring delay'
try { $null = $wc.DownloadData("$base/__down?bytes=0") } catch { 'STATUS Internet=Cannot reach the speed test server|bad'; 'FIX Test the connection=network.test-connection'; 'RESULT fail No internet connection'; exit 1 }
$lat = @(1..6 | ForEach-Object { Measure-Ms { $null = $wc.DownloadData("$base/__down?bytes=0") } })
$min = [math]::Round(($lat | Measure-Object -Minimum).Minimum)
$jit = [math]::Round((($lat | Measure-Object -Maximum).Maximum - ($lat | Measure-Object -Minimum).Minimum))
$tone = if ($min -le 60) { 'ok' } elseif ($min -le 150) { 'warn' } else { 'bad' }
"STATUS Delay (ping)=$min ms (varies by $jit ms)|$tone"

'PROGRESS 35 Measuring download speed'
$down = @()
foreach ($size in 5000000, 25000000) {
  $ms = Measure-Ms { $null = $wc.DownloadData("$base/__down?bytes=$size") }
  if ($ms -gt 0) { $down += ($size * 8 / 1e6) / ($ms / 1000) }
}
if ($down.Count) {
  $mbps = [math]::Round(($down | Measure-Object -Maximum).Maximum, 1)
  $tone = if ($mbps -ge 25) { 'ok' } elseif ($mbps -ge 8) { 'warn' } else { 'bad' }
  "STATUS Download=$mbps Mbps|$tone"
}

'PROGRESS 75 Measuring upload speed'
$payload = New-Object byte[] 5000000
$ms = Measure-Ms { $null = $wc.UploadData("$base/__up", 'POST', $payload) }
if ($ms -gt 0 -and $?) {
  $upMbps = [math]::Round((5000000 * 8 / 1e6) / ($ms / 1000), 1)
  $tone = if ($upMbps -ge 5) { 'ok' } elseif ($upMbps -ge 2) { 'warn' } else { 'bad' }
  "STATUS Upload=$upMbps Mbps|$tone"
} else { 'STATUS Upload=Could not measure|warn' }
'PROGRESS 100'
# Slow or weak Wi-Fi: a crowded channel is a common cause.
if (($sig -and $sig -lt 70) -or ($mbps -and $mbps -lt 25 -and $ssid)) { 'FIX Check Wi-Fi channels=network.wifi-channels' }
'Speeds are measured to Cloudflare from this PC; other devices using the internet at the same time make them lower.'
