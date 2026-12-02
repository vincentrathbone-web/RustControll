# Change Office edition with Microsoft's Office Deployment Tool: add the new product and remove the old one
# in one configuration, keeping the installed language, bitness and update channel.
$ErrorActionPreference = 'Stop'
$allowed = 'O365BusinessRetail', 'O365ProPlusRetail', 'O365HomePremRetail', 'HomeBusiness2024Retail', 'Home2024Retail', 'HomeBusiness2021Retail', 'Professional2021Retail'
$target = "$env:RC_INPUT_TARGET".Trim()
if ($target -notin $allowed) { "RESULT fail Unknown edition '$target'"; exit 1 }
$key = "$env:RC_INPUT_PRODUCT_KEY".Trim().ToUpper()
if ($key -and $key -notmatch '^([A-Z0-9]{5}-){4}[A-Z0-9]{5}$') { 'RESULT fail That does not look like a product key (5 groups of 5)'; exit 1 }
if (-not $key -and $target -notlike 'O365*') { 'RESULT fail This edition needs a product key'; exit 1 }

$cfg = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration' -ErrorAction SilentlyContinue
if (-not $cfg -or -not $cfg.ProductReleaseIds) { 'No Click-to-Run Office found. Use "Install Microsoft 365" instead.'; 'RESULT fail No Click-to-Run Office installed'; exit 1 }
$old = @($cfg.ProductReleaseIds -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ -and $_ -notmatch '^(Visio|Project|Access|LanguagePack|ProofingTools|OneNote)' })
"Installed: $($cfg.ProductReleaseIds) ($($cfg.Platform), $($cfg.ClientCulture), version $($cfg.VersionToReport))"
if ($old -contains $target) { "$target is already installed."; 'RESULT ok Nothing to change'; exit 0 }

$running = @(Get-Process winword, excel, powerpnt, outlook, onenote, msaccess, mspub -ErrorAction SilentlyContinue)
if ($running.Count) { "Close these first: $(($running | ForEach-Object ProcessName | Sort-Object -Unique) -join ', ')"; 'RESULT fail Office apps are open'; exit 1 }

$channels = @{ '492350f6-3a01-4f97-b9c0-c7c6ddf67d60' = 'Current'; '55336b82-a18d-4dd6-b5f6-9e5095c314a6' = 'MonthlyEnterprise'; '7ffbc6bf-bc32-4f92-8982-f9dd17fd3114' = 'SemiAnnual'; 'b8f9b850-328d-4355-9145-c59439a0c4cf' = 'SemiAnnualPreview'; '64256afe-f5d9-4f86-8936-8840a6a4f5be' = 'CurrentPreview' }
$channel = 'Current'
foreach ($g in $channels.Keys) { if ("$($cfg.CDNBaseUrl)" -match $g) { $channel = $channels[$g] } }
if ($target -notlike 'O365*') { $channel = 'Current' } # retail 2021/2024 editions use the Current channel
$bits = if ($cfg.Platform -eq 'x86') { '32' } else { '64' }
$lang = if ($cfg.ClientCulture) { $cfg.ClientCulture } else { 'MatchOS' }

$dir = Join-Path $env:TEMP "rc-odt-$(Get-Date -Format yyyyMMddHHmmss)"
New-Item -ItemType Directory -Path $dir | Out-Null
$setup = Join-Path $dir 'setup.exe'
'Downloading the Office Deployment Tool from Microsoft...'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest 'https://officecdn.microsoft.com/pr/wsus/setup.exe' -OutFile $setup -UseBasicParsing
$sig = Get-AuthenticodeSignature $setup
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { 'RESULT fail The download is not signed by Microsoft. Stopped.'; exit 1 }
'Signed by Microsoft: OK'

$pidAttr = if ($key) { " PIDKEY=`"$key`"" } else { '' }
$removes = ($old | ForEach-Object { "    <Product ID=`"$_`"><Language ID=`"$lang`" /></Product>" }) -join "`r`n"
@"
<Configuration>
  <Add OfficeClientEdition="$bits" Channel="$channel">
    <Product ID="$target"$pidAttr>
      <Language ID="$lang" />
      <ExcludeApp ID="Groove" />
    </Product>
  </Add>
  <Remove>
$removes
  </Remove>
  <Display Level="Full" />
  <Property Name="FORCEAPPSHUTDOWN" Value="FALSE" />
</Configuration>
"@ | Set-Content -Path (Join-Path $dir 'configuration.xml') -Encoding UTF8

"Changing to $target and removing $($old -join ', '). The Office installer window shows the progress..."
$p = Start-Process -FilePath $setup -ArgumentList '/configure', (Join-Path $dir 'configuration.xml') -WorkingDirectory $dir -Wait -PassThru
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
if ($p.ExitCode -ne 0) { "RESULT fail The Office installer stopped with code $($p.ExitCode)"; exit 1 }
$now = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration').ProductReleaseIds
"Installed now: $now"
if ($target -like 'O365*') { 'RESULT ok Office edition changed. Open Word and sign in to activate.' }
else { 'RESULT ok Office edition changed and the key is installed.' }
