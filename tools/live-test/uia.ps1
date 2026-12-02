param([int]$ProcId, [string]$Name, [switch]$List, [string]$Value, [int]$Nth = 0, [switch]$Expand)
# Finds a control by its accessible name in one process's window and invokes (clicks) it.
# -Value sets a text box instead. -Expand opens a folder row (a row's plain action selects or unselects it). -Nth picks the 2nd, 3rd, ... control with the same name (0-based).
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$cond = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $ProcId)
$win = $A::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if (-not $win) { throw "window not found" }
$all = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
if ($List) {
  foreach ($e in $all) { "{0} | {1}" -f $e.Current.ControlType.ProgrammaticName, $e.Current.Name }
  return
}
$setValue = $PSBoundParameters.ContainsKey("Value")
if ($Expand) {
  $m = @($all | Where-Object { $_.Current.Name -eq $Name })
  if ($m.Count -le $Nth) { throw "control $Name not found" }
  $p = $null
  if (-not $m[$Nth].TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$p)) { throw "$Name cannot be expanded" }
  $p.Expand(); "expanded $Name"; return
}
$seen = 0
foreach ($e in $all) {
  if ($e.Current.Name -ne $Name) { continue }
  $p = $null
  if ($setValue) {
    if (-not $e.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { continue }
    if ($seen++ -lt $Nth) { continue }
    $p.SetValue($Value); "set $Name"; return
  }
  $inv = $e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)
  $sel = $false
  if (-not $inv -and -not $e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) {
    if (-not $e.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { continue }
    $sel = $true
  }
  if ($seen++ -lt $Nth) { continue }
  if ($sel) { $p.Select(); "selected $Name" }
  elseif ($inv) { $p.Invoke(); "invoked $Name" } else { $p.Toggle(); "toggled $Name" }
  return
}
throw "control '$Name' not found or not clickable"
