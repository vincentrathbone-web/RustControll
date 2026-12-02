# Makes an unsigned, side-loadable MSIX of the client app.
# Run from the repo root:
#   pwsh tools/make-msix.ps1 -Exe D:\Tools\rc-client\RustControll.exe -Version 0.6.0 -Out D:\Tools\rc-release-0.6.0
# Install (Windows 11 only), in PowerShell run as administrator (an unsigned package with an exe
# is installed for all users, so a normal user gets error 0x80073D2B):
#   Add-AppxPackage -Path RustControll-0.6.0.msix -AllowUnsigned
# Remove (no admin needed): Get-AppxPackage ControllITServices.RustControll | Remove-AppxPackage
# Microsoft meant unsigned packages for testing, not wide distribution; signing needs a certificate.
# The package runs like the portable exe (no Windows service) and is updated by installing a newer package.
param(
    [Parameter(Mandatory)] [string]$Exe,
    [Parameter(Mandatory)] [string]$Version,
    [Parameter(Mandatory)] [string]$Out
)
$ErrorActionPreference = 'Stop'

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $sdk) { throw "makeappx.exe not found (install the Windows 10/11 SDK)." }

$parts = $Version.TrimStart('v').Split('.')
while ($parts.Count -lt 4) { $parts += '0' }
$msixVersion = ($parts[0..3] -join '.')

$layout = Join-Path $env:TEMP "rc-msix-layout"
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory -Force "$layout\Assets" | Out-Null
Copy-Item $Exe "$layout\RustControll.exe"

Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Image]::FromFile((Resolve-Path "res/brand/app-icon.png"))
function Save-Logo([int]$size, [string]$name) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.DrawImage($src, 0, 0, $size, $size)
    $g.Dispose()
    $bmp.Save("$layout\Assets\$name", [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
Save-Logo 44 'Square44x44Logo.png'
Save-Logo 150 'Square150x150Logo.png'
Save-Logo 50 'StoreLogo.png'
$src.Dispose()

# The OID in Publisher marks the package as unsigned; Windows then accepts it with -AllowUnsigned.
@"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap uap10 rescap">
  <Identity Name="ControllITServices.RustControll"
            Publisher="CN=Controll IT Services, O=Controll IT Services (Pty) Ltd., C=ZA, OID.2.25.311729368913984317654407730594956997722=1"
            Version="$msixVersion" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>RustControll</DisplayName>
    <PublisherDisplayName>Controll IT Services (Pty) Ltd.</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="en-us" />
  </Resources>
  <Applications>
    <Application Id="RustControll" Executable="RustControll.exe"
                 uap10:RuntimeBehavior="packagedClassicApp" uap10:TrustLevel="mediumIL">
      <uap:VisualElements DisplayName="RustControll" Description="Remote support by Controll IT Services"
                          BackgroundColor="transparent"
                          Square150x150Logo="Assets\Square150x150Logo.png"
                          Square44x44Logo="Assets\Square44x44Logo.png" />
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
</Package>
"@ | Set-Content -Encoding utf8 "$layout\AppxManifest.xml"

New-Item -ItemType Directory -Force $Out | Out-Null
$msix = Join-Path $Out "RustControll-$($parts[0..2] -join '.').msix"
& $sdk.FullName pack /d $layout /p $msix /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed" }
Remove-Item $layout -Recurse -Force
"Made $msix"
