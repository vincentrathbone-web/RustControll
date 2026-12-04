# Check disk health: health each physical disk reports, and free space per drive letter. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'
function Format-Size([double]$b) { if ($b -ge 1TB) { '{0:N1} TB' -f ($b / 1TB) } else { '{0:N0} GB' -f ($b / 1GB) } }

$disks = Get-PhysicalDisk | Sort-Object DeviceId
foreach ($d in $disks) {
  $tone = switch ($d.HealthStatus) { 'Healthy' { 'ok' } 'Warning' { 'warn' } default { 'bad' } }
  $kind = if ($d.MediaType -in 'SSD', 'HDD') { "$($d.MediaType), " } else { '' }
  "STATUS $($d.FriendlyName)=$($d.HealthStatus) - $kind$(Format-Size $d.Size)|$tone"
  if ($tone -ne 'ok') { $sick = $true }
  "Disk $($d.DeviceId): $($d.FriendlyName), bus $($d.BusType), status $($d.OperationalStatus)"
}
if (-not $disks) { 'STATUS Disks=Could not read disk health|warn' }

$vols = Get-Volume | Where-Object { $_.DriveLetter -and $_.DriveType -eq 'Fixed' -and $_.Size -gt 0 } | Sort-Object DriveLetter
foreach ($v in $vols) {
  $pct = [math]::Round(100 * $v.SizeRemaining / $v.Size)
  $tone = if ($pct -lt 5) { 'bad' } elseif ($pct -lt 15) { 'warn' } else { 'ok' }
  $name = if ($v.FileSystemLabel) { "Drive $($v.DriveLetter): ($($v.FileSystemLabel))" } else { "Drive $($v.DriveLetter):" }
  "STATUS $name=$(Format-Size $v.SizeRemaining) free of $(Format-Size $v.Size) ($pct%)|$tone"
  if ($tone -ne 'ok') { $full = $true }
}

# Ways to fix what was found.
if ($full) { 'FIX Clean up disk space=cleanup.disk-space' }
if ($sick) {
  'A disk reports a problem: back up important files soon, and ask your support person about replacing it.'
  'FIX Check system files=repair.system-files'
}
