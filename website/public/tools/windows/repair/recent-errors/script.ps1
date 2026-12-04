# Show recent errors: critical and error events from the System and Application logs, last 24 hours.
# Repeats of the same message are shown once, with how many times it happened.
$since = (Get-Date).AddDays(-1)
$events = @(Get-WinEvent -FilterHashtable @{ LogName = 'System', 'Application'; Level = 1, 2; StartTime = $since } -MaxEvents 500 -ErrorAction SilentlyContinue)
if ($events.Count -eq 0) {
  'No errors logged in the last 24 hours.'
  'RESULT ok No errors in the last 24 hours'
  exit 0
}

function Get-FirstLine($e) {
  if (-not $e.Message) { return "(event $($e.Id), no message)" }
  $parts = @($e.Message -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
  $m = $parts[0]
  if ($m.EndsWith(':') -and $parts.Count -gt 1) { $m = "$m $($parts[1])" }
  if ($m.Length -gt 150) { $m = $m.Substring(0, 147) + '...' }
  $m
}

$groups = $events | Group-Object { "$($_.ProviderName)|$($_.Id)" } | Sort-Object { $_.Group[0].TimeCreated } -Descending
"$($events.Count) errors in the last 24 hours, $($groups.Count) different kinds (newest first):"
''
foreach ($g in $groups | Select-Object -First 40) {
  $e = $g.Group[0]
  $times = if ($g.Count -gt 1) { "  ($($g.Count) times)" } else { '' }
  '{0:dd MMM HH:mm}  {1}: {2}{3}' -f $e.TimeCreated, $e.ProviderName, (Get-FirstLine $e), $times
}
if ($groups.Count -gt 40) { "... and $($groups.Count - 40) more kinds." }
$tone = if ($groups.Count -gt 15) { 'warn' } else { 'ok' }
# Many different errors: repairing Windows' own files often helps.
if ($tone -eq 'warn') {
  'FIX Check system files=repair.system-files'
  'FIX Repair the Windows image=repair.windows-image'
}
"RESULT $tone $($events.Count) errors, $($groups.Count) different kinds"
