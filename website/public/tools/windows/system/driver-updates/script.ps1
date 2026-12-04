# Install driver updates: searches, downloads and installs the driver updates Windows Update
# offers for this PC, with Windows Update's own API.
$Kind = 'Driver'; $Noun = 'driver updates'
$ErrorActionPreference = 'Stop'
try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $session.ClientApplicationID = 'RustControll'
  'PROGRESS 5 Asking Windows Update (this can take a minute)'
  $res = $session.CreateUpdateSearcher().Search("IsInstalled=0 and IsHidden=0 and Type='$Kind'")
} catch {
  "Windows Update did not answer: $($_.Exception.Message)"
  'FIX Reset Windows Update=repair.windows-update-reset'
  'RESULT fail Windows Update did not answer'
  exit 1
}
if ($res.Updates.Count -eq 0) { "RESULT ok No $Noun waiting"; exit 0 }

$todo = New-Object -ComObject Microsoft.Update.UpdateColl
foreach ($u in $res.Updates) {
  if ($u.InstallationBehavior.CanRequestUserInput) { "Skipped (it needs someone at the PC): $($u.Title)"; continue }
  if (-not $u.EulaAccepted) { $u.AcceptEula() }
  [void]$todo.Add($u)
  "Waiting: $($u.Title)"
}
if ($todo.Count -eq 0) { "RESULT warn The waiting $Noun need someone at the PC; install them in Settings > Windows Update"; exit 0 }

"PROGRESS 15 Downloading $($todo.Count) update(s)"
try {
  $dl = $session.CreateUpdateDownloader()
  $dl.Updates = $todo
  $null = $dl.Download()
} catch {
  "Download failed: $($_.Exception.Message)"
  'FIX Reset Windows Update=repair.windows-update-reset'
  'RESULT fail The download failed'
  exit 1
}

$ok = 0; $failed = 0; $restart = $false; $i = 0
foreach ($u in $todo) {
  $i++
  "PROGRESS $([int](40 + 60 * ($i - 1) / $todo.Count)) Installing $i of $($todo.Count)"
  if (-not $u.IsDownloaded) { "Not downloaded: $($u.Title)"; $failed++; continue }
  $one = New-Object -ComObject Microsoft.Update.UpdateColl
  [void]$one.Add($u)
  try {
    $inst = $session.CreateUpdateInstaller()
    $inst.Updates = $one
    $r = $inst.Install()
    # 2 = done, 3 = done with errors, 4 = failed, 5 = stopped.
    if ($r.ResultCode -in 2, 3) { $ok++; "Installed: $($u.Title)" } else { $failed++; "Failed (code $($r.ResultCode)): $($u.Title)" }
    if ($r.RebootRequired) { $restart = $true }
  } catch { $failed++; "Failed: $($u.Title) - $($_.Exception.Message)" }
}
'PROGRESS 100'
if ($restart) { 'REBOOT' }
if ($failed) {
  'FIX Reset Windows Update=repair.windows-update-reset'
  "RESULT warn $ok installed, $failed failed"
} else { "RESULT ok $ok update(s) installed$(if ($restart) { '; restart the PC to finish' })" }
