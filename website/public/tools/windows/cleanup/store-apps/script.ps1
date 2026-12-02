# Remove the Store apps picked in $env:RC_INPUT_APPS (one package name per line), for every user, and
# de-provision them so new users don't get them. Core parts are refused even if picked.
$ErrorActionPreference = 'Stop'
$never = 'Microsoft.WindowsStore', 'Microsoft.DesktopAppInstaller', 'Microsoft.SecHealthUI', 'Microsoft.StorePurchaseApp',
  'Microsoft.WindowsTerminal', 'Microsoft.VCLibs', 'Microsoft.UI.Xaml', 'Microsoft.NET', 'Microsoft.Windows.ShellExperienceHost',
  'Microsoft.Windows.StartMenuExperienceHost', 'Microsoft.AAD.BrokerPlugin', 'Microsoft.AccountsControl', 'Microsoft.WindowsAppRuntime'
$names = @("$env:RC_INPUT_APPS" -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
if ($names.Count -eq 0) { 'RESULT fail No apps were picked'; exit 1 }
$prov = @(Get-AppxProvisionedPackage -Online)
$ok = 0; $bad = 0
foreach ($n in $names) {
  if ($n -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]*$' -or ($never | Where-Object { $n -like "$_*" })) { "Skipped $n (not allowed)"; continue }
  $done = $false
  foreach ($p in @(Get-AppxPackage -AllUsers -Name $n)) {
    try { Remove-AppxPackage -Package $p.PackageFullName -AllUsers -ErrorAction Stop; "Removed $($p.Name) $($p.Version)"; $done = $true }
    catch { "Could not remove $($p.Name): $($_.Exception.Message)"; $bad++ }
  }
  foreach ($pp in $prov | Where-Object DisplayName -eq $n) {
    try { $null = Remove-AppxProvisionedPackage -Online -PackageName $pp.PackageName -ErrorAction Stop; "Stopped $n coming back for new users"; $done = $true }
    catch { "Could not de-provision $n : $($_.Exception.Message)"; $bad++ }
  }
  if ($done) { $ok++ } elseif (-not $bad) { "$n was not installed" }
}
if ($bad) { "RESULT warn Removed $ok app(s); $bad step(s) failed" } else { "RESULT ok Removed $ok app(s)" }
