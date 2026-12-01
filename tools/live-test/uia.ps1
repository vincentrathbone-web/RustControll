param([int]$ProcId, [string]$Name, [switch]$List, [string]$Value, [int]$Nth = 0)
# Finds a control by its accessible name in one process's window and invokes (clicks) it.
# -Value sets a text box instead. -Nth picks the 2nd, 3rd, ... control with the same name (0-based).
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
  if (-not $inv -and -not $e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { continue }
  if ($seen++ -lt $Nth) { continue }
  if ($inv) { $p.Invoke(); "invoked $Name" } else { $p.Toggle(); "toggled $Name" }
  return
}
throw "control '$Name' not found or not clickable"
