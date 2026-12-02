# Check system files: runs Windows' own System File Checker (sfc /scannow).
'Starting the scan. This can take 10 to 20 minutes; please leave the PC on.'
$lines = New-Object System.Collections.Generic.List[string]
sfc.exe /scannow | ForEach-Object {
  $t = ($_ -replace "`0", '').Trim()
  if ($t) {
    $t
    $lines.Add($t)
    if ($t -match '(\d+)%') { "PROGRESS $($matches[1]) Checking system files" }
  }
}
$all = $lines -join ' '
if ($all -match 'did not find any integrity violations') { 'RESULT ok No damaged files found' }
elseif ($all -match 'successfully repaired') { 'RESULT ok Damaged files were found and repaired'; 'REBOOT' }
elseif ($all -match 'unable to fix') { 'RESULT warn Some files could not be repaired. Run "Repair the Windows image", then this check again.' }
elseif ($all -match 'could not perform') { 'RESULT fail Windows could not run the check. Restart the PC and try again.'; exit 1 }
elseif ($LASTEXITCODE -ne 0) { 'RESULT fail The check stopped with an error'; exit 1 }
else { 'RESULT ok The check finished' }
