# Install Microsoft 365 with Microsoft's Office Deployment Tool (ODT), from Microsoft's own download server.
$ErrorActionPreference = 'Stop'
$allowed = 'O365BusinessRetail', 'O365HomePremRetail', 'O365ProPlusRetail'
$product = "$env:RC_INPUT_PRODUCT".Trim()
if ($product -notin $allowed) { "RESULT fail Unknown product '$product'"; exit 1 }

$dir = Join-Path $env:TEMP "rc-odt-$(Get-Date -Format yyyyMMddHHmmss)"
New-Item -ItemType Directory -Path $dir | Out-Null
$setup = Join-Path $dir 'setup.exe'

'Downloading the Office Deployment Tool from Microsoft...'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest 'https://officecdn.microsoft.com/pr/wsus/setup.exe' -OutFile $setup -UseBasicParsing

$sig = Get-AuthenticodeSignature $setup
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {
  'RESULT fail The download is not signed by Microsoft. Stopped.'
  exit 1
}
"Signed by Microsoft: OK ($($sig.SignerCertificate.Subject -replace ',.*$', ''))"

$arch = if ([Environment]::Is64BitOperatingSystem) { '64' } else { '32' }
@"
<Configuration>
  <Add OfficeClientEdition="$arch" Channel="Current">
    <Product ID="$product">
      <Language ID="MatchOS" />
      <ExcludeApp ID="Groove" />
    </Product>
  </Add>
  <Display Level="Full" />
  <Property Name="FORCEAPPSHUTDOWN" Value="FALSE" />
</Configuration>
"@ | Set-Content -Path (Join-Path $dir 'configuration.xml') -Encoding UTF8

"Installing $product. The Office installer window shows the progress..."
$p = Start-Process -FilePath $setup -ArgumentList '/configure', (Join-Path $dir 'configuration.xml') -WorkingDirectory $dir -Wait -PassThru
if ($p.ExitCode -ne 0) { "RESULT fail The Office installer stopped with code $($p.ExitCode)"; exit 1 }
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
'RESULT ok Microsoft 365 is installed. Open Word and sign in to activate.'
