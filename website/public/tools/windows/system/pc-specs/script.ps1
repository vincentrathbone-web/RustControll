# Show PC specs. Changes nothing.
$ErrorActionPreference = 'SilentlyContinue'
function Format-Size([double]$b) { if ($b -ge 1TB) { '{0:N1} TB' -f ($b / 1TB) } else { '{0:N0} GB' -f ($b / 1GB) } }

$cs = Get-CimInstance Win32_ComputerSystem
$bios = Get-CimInstance Win32_BIOS
$os = Get-CimInstance Win32_OperatingSystem
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'

"STATUS Computer name=$($env:COMPUTERNAME)"
"STATUS Maker and model=$($cs.Manufacturer) $($cs.Model)"
if ($bios.SerialNumber -and $bios.SerialNumber -notmatch 'O\.?E\.?M|Default|To be filled|^0+$') { "STATUS Serial number=$($bios.SerialNumber)" }

foreach ($cpu in Get-CimInstance Win32_Processor) {
  "STATUS Processor=$($cpu.Name.Trim()) ($($cpu.NumberOfCores) cores, $($cpu.NumberOfLogicalProcessors) threads)"
}

$mods = @(Get-CimInstance Win32_PhysicalMemory)
$total = ($mods | Measure-Object Capacity -Sum).Sum
if (-not $total) { $total = $cs.TotalPhysicalMemory }
$speed = ($mods | Measure-Object ConfiguredClockSpeed -Maximum).Maximum
$slots = (Get-CimInstance Win32_PhysicalMemoryArray | Measure-Object MemoryDevices -Sum).Sum
$gb = [math]::Round($total / 1GB)
$tone = if ($gb -lt 8) { 'warn' } else { 'ok' }
$extra = @()
if ($speed) { $extra += "$speed MT/s" }
if ($mods.Count) { $extra += "$($mods.Count) stick$(if ($mods.Count -ne 1) { 's' })$(if ($slots) { " in $slots slots" })" }
"STATUS Memory=$gb GB$(if ($extra) { ' (' + ($extra -join ', ') + ')' })|$tone"

foreach ($d in Get-PhysicalDisk | Sort-Object DeviceId) {
  $kind = if ($d.MediaType -in 'SSD', 'HDD') { $d.MediaType } else { $d.BusType }
  "STATUS Disk $($d.DeviceId)=$($d.FriendlyName) - $(Format-Size $d.Size) $kind"
}
foreach ($g in Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Remote|Mirror|Virtual Display|Parsec|Meta Virtual' }) {
  $vram = if ($g.AdapterRAM -gt 0) { " ($([math]::Round($g.AdapterRAM / 1GB)) GB+)" } else { '' }
  "STATUS Graphics=$($g.Name)$vram"
}
$res = Get-CimInstance Win32_VideoController | Where-Object CurrentHorizontalResolution | Select-Object -First 1
if ($res) { "STATUS Screen=$($res.CurrentHorizontalResolution) x $($res.CurrentVerticalResolution) at $($res.CurrentRefreshRate) Hz" }

$ver = if ($cv.DisplayVersion) { $cv.DisplayVersion } else { $cv.ReleaseId }
"STATUS Windows=$($os.Caption -replace '^Microsoft ', '') $ver (build $($cv.CurrentBuild).$($cv.UBR))"
"STATUS Installed on=$($os.InstallDate.ToString('d MMM yyyy'))"
$up = (Get-Date) - $os.LastBootUpTime
$tone = if ($up.TotalDays -gt 14) { 'warn' } else { 'ok' }
"STATUS Running since last restart=$([int]$up.TotalDays) days $($up.Hours) h|$tone"
"STATUS BIOS=$($bios.Manufacturer) $($bios.SMBIOSBIOSVersion) ($(if ($bios.ReleaseDate) { $bios.ReleaseDate.ToString('d MMM yyyy') }))"
