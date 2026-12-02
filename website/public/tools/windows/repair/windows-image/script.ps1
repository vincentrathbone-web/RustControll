# Repair the Windows image: DISM /RestoreHealth (uses Windows Update for good copies).
'Checking and repairing the Windows component store. This can take 10 to 30 minutes.'
dism.exe /Online /English /Cleanup-Image /RestoreHealth | ForEach-Object {
  $t = ($_ -replace "`0", '').Trim()
  if ($t) {
    $t
    if ($t -match '(\d+)\.\d+%') { "PROGRESS $($matches[1]) Repairing the Windows image" }
  }
}
switch ($LASTEXITCODE) {
  0 { 'RESULT ok The Windows image is healthy'; break }
  3010 { 'RESULT ok Repaired. Restart the PC to finish.'; 'REBOOT'; break }
  default { "RESULT fail DISM stopped with error $LASTEXITCODE. Check the internet connection and try again."; exit 1 }
}
