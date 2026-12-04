# Clean up disk space: temp files older than 2 days, Windows Update's finished downloads and the
# delivery optimisation cache. Optional: Recycle Bin, old Windows update files (DISM). Personal
# files are never touched.
$ErrorActionPreference = 'SilentlyContinue'
$extras = @("$env:RC_INPUT_EXTRAS" -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
$drive = $env:SystemDrive.TrimEnd(':')
function Get-FreeBytes { (Get-PSDrive $drive).Free }
function Format-Size([double]$b) { if ($b -ge 1GB) { '{0:N1} GB' -f ($b / 1GB) } else { '{0:N0} MB' -f ($b / 1MB) } }
$before = Get-FreeBytes
"Free on ${drive}: before: $(Format-Size $before)"
$cutoff = (Get-Date).AddDays(-2)

function Clear-Old([string]$path) {
  if (-not (Test-Path -LiteralPath $path)) { return }
  # Files in use are skipped (they belong to programs that are running).
  Get-ChildItem -LiteralPath $path -Recurse -Force -File | Where-Object { $_.LastWriteTime -lt $cutoff } |
    Remove-Item -Force
  Get-ChildItem -LiteralPath $path -Recurse -Force -Directory | Sort-Object { $_.FullName.Length } -Descending |
    Where-Object { -not (Get-ChildItem -LiteralPath $_.FullName -Force) } | Remove-Item -Force
}

'PROGRESS 10 Removing temporary files'
Clear-Old (Join-Path $env:windir 'Temp')
foreach ($u in Get-ChildItem (Join-Path $env:SystemDrive 'Users') -Directory -Force) {
  Clear-Old (Join-Path $u.FullName 'AppData\Local\Temp')
}
"Temporary files: done"

'PROGRESS 35 Removing finished Windows Update downloads'
Stop-Service wuauserv, bits -Force
Remove-Item (Join-Path $env:windir 'SoftwareDistribution\Download\*') -Recurse -Force
Start-Service bits, wuauserv
"Windows Update downloads: done"

'PROGRESS 50 Clearing the delivery optimisation cache'
Delete-DeliveryOptimizationCache -Force
"Delivery optimisation cache: done"

if ($extras -contains 'recycle') {
  'PROGRESS 60 Emptying the Recycle Bin'
  Clear-RecycleBin -Force
  "Recycle Bin: emptied"
}
if ($extras -contains 'components') {
  'PROGRESS 65 Removing old Windows update files (this can take a while)'
  & dism.exe /Online /Cleanup-Image /StartComponentCleanup /NoRestart | ForEach-Object { if ($_ -match '\S') { $_ } }
}

'PROGRESS 100'
$after = Get-FreeBytes
$freed = [math]::Max(0, $after - $before)
"Free on ${drive}: after: $(Format-Size $after)"
$size = (Get-PSDrive $drive).Used + $after
$pct = if ($size) { [math]::Round(100 * $after / $size) } else { 0 }
if ($pct -lt 10) {
  'Still under 10% free: move big files (videos, old downloads) to another drive, or remove programs you no longer use.'
  "RESULT warn Freed $(Format-Size $freed); still only $pct% free"
} else { "RESULT ok Freed $(Format-Size $freed); $(Format-Size $after) free ($pct%)" }
