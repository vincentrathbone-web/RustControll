# Test the connection: adapter, router, DNS, internet. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'

$adapters = @(Get-NetAdapter -Physical | Where-Object Status -eq 'Up')
if ($adapters.Count -eq 0) {
  'STATUS Adapter=No network adapter is connected|bad'
  'FIX Reset the network=network.reset'
  'RESULT fail Not connected to any network'
  exit 1
}
foreach ($a in $adapters) { "STATUS Adapter=$($a.Name) - connected - $($a.LinkSpeed)|ok" }

$route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | Select-Object -First 1
if ($route -and $route.NextHop -ne '0.0.0.0') {
  $ping = New-Object System.Net.NetworkInformation.Ping
  $times = @(1..3 | ForEach-Object { $r = $ping.Send($route.NextHop, 1000); if ($r.Status -eq 'Success') { $r.RoundtripTime } })
  if ($times.Count) {
    $avg = [math]::Round(($times | Measure-Object -Average).Average)
    $tone = if ($avg -gt 50) { 'warn' } else { 'ok' }
    "STATUS Router=$($route.NextHop) - $avg ms|$tone"
  } else { "STATUS Router=$($route.NextHop) - no answer to ping (some routers block it)|warn" }
} else { 'STATUS Router=No default gateway|bad'; $needReset = $true }

# Ask the DNS server directly (skips this PC's cache), so the time is the server's real speed.
Import-Module DnsClient
$serverList = @((Get-DnsClientServerAddress -AddressFamily IPv4 | Where-Object { $_.ServerAddresses } | Select-Object -First 1).ServerAddresses)
$servers = $serverList -join ', '
$sw = [Diagnostics.Stopwatch]::StartNew()
if ($serverList.Count) { $dns = Resolve-DnsName 'www.microsoft.com' -Server $serverList[0] -DnsOnly -Type A }
else { $dns = Resolve-DnsName 'www.microsoft.com' -DnsOnly -NoHostsFile -Type A }
$sw.Stop()
if ($dns) {
  $ms = $sw.ElapsedMilliseconds
  $tone = if ($ms -gt 300) { 'warn' } else { 'ok' }
  $label = if ($ms -gt 300) { 'Slow' } else { 'Working' }
  "STATUS DNS=$label - $ms ms ($servers)|$tone"
} else { "STATUS DNS=Cannot look up web addresses ($servers)|bad"; $needDns = $true }

try {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $page = Invoke-WebRequest 'http://www.msftconnecttest.com/connecttest.txt' -UseBasicParsing -TimeoutSec 10
  $sw.Stop()
  if ($page.Content -eq 'Microsoft Connect Test') { "STATUS Internet=Working - $($sw.ElapsedMilliseconds) ms|ok" }
  else { 'STATUS Internet=A login page is in the way (hotel or guest Wi-Fi?)|warn'; 'LINK Open the login page=https://www.msftconnecttest.com/redirect' }
} catch { 'STATUS Internet=Not reachable|bad'; $needReset = $true }

# Ways to fix what was found.
if ($needDns -or $dns -and $ms -gt 300) { 'FIX Clear the DNS cache=network.flush-dns' }
if ($needReset -or $needDns) { 'FIX Reset the network=network.reset' }
