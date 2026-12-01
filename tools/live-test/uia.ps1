param([int]$ProcId, [string]$Name, [switch]$List)
# Finds a control by its accessible name in one process's window and invokes (clicks) it.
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
foreach ($e in $all) {
  if ($e.Current.Name -eq $Name) {
    $p = $null
    if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); "invoked $Name"; return }
    if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $p.Toggle(); "toggled $Name"; return }
  }
}
throw "control '$Name' not found or not clickable"
