# Reset Windows Update: stop the services, rename the download caches (kept as backups), start the services.
$services = 'wuauserv', 'bits', 'cryptsvc', 'msiserver'
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$failed = $false

foreach ($s in $services) {
  "Stopping $s..."
  try { Stop-Service -Name $s -Force -ErrorAction Stop } catch { "  could not stop $s : $($_.Exception.Message)" }
}

$folders = @((Join-Path $env:windir 'SoftwareDistribution'), (Join-Path $env:windir 'System32\catroot2'))
foreach ($f in $folders) {
  if (Test-Path $f) {
    $new = "$(Split-Path $f -Leaf).old-$stamp"
    try { Rename-Item -Path $f -NewName $new -ErrorAction Stop; "Renamed $f to $new" }
    catch { "  could not rename $f : $($_.Exception.Message)"; $failed = $true }
  }
}

foreach ($s in $services) {
  "Starting $s..."
  try { Start-Service -Name $s -ErrorAction Stop } catch { "  $s did not start (it may start by itself when needed)" }
}

if ($failed) { 'RESULT warn Services restarted, but a folder could not be renamed. Restart the PC and run this again.' }
else { 'RESULT ok Windows Update was reset. Check for updates again in Settings.' }
