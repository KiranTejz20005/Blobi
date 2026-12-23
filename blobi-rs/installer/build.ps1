<#
.SYNOPSIS
  Builds the release exes and Blobi's installer: dist\Blobi-Setup-<version>.exe

.DESCRIPTION
  Needs Rust and the Visual C++ build tools. NSIS is taken from -Nsis, or the official 3.11 zip is
  downloaded once, from where Tauri keeps it, and checked. cloudflared.exe, which the
  phone's public link uses, comes from resources\bin (npm run postinstall or
  scripts\fetch-cloudflared.cjs puts it there); without it the build stops.

.EXAMPLE
  .\build.ps1
  .\build.ps1 -SkipBuild -Test     # an installer under another name, to try beside a real Blobi
#>
[CmdletBinding()]
param(
  [string]$Nsis,        # a folder with makensis.exe in it
  [switch]$SkipBuild,   # package what is in target\release
  [switch]$Test,
  [string]$Out
)
$ErrorActionPreference = 'Stop'
$rust = Split-Path $PSScriptRoot
$repo = Split-Path $rust
$version = [regex]::Match((Get-Content "$rust\Cargo.toml" -Raw), '(?ms)^\[workspace\.package\].*?^version = "([^"]+)"').Groups[1].Value
if (-not $version) { throw 'no version in Cargo.toml' }

if (-not $SkipBuild) {
  cargo build --release --locked --manifest-path "$rust\Cargo.toml" -p blobi-app -p blobi-hook
  if ($LASTEXITCODE) { throw 'cargo failed' }
}

if (-not $Nsis) {
  $Nsis = "$rust\target\nsis-3.11"
  if (-not (Test-Path "$Nsis\makensis.exe")) {
    $archive = "$Nsis.zip"
    [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing 'https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.11/nsis-3.11.zip' -OutFile $archive
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne 'c7d27f780ddb6cffb4730138cd1591e841f4b7edb155856901cdf5f214394fa1') {
      Remove-Item $archive
      throw 'NSIS came with the wrong checksum'
    }
    Expand-Archive $archive (Split-Path $Nsis) -Force
    Remove-Item $archive
  }
}
$makensis = "$Nsis\makensis.exe"
if (-not (Test-Path $makensis)) { throw "no makensis.exe in $Nsis" }

$cloudflared = "$repo\resources\bin\cloudflared.exe"
if (-not (Test-Path $cloudflared)) { throw 'resources\bin\cloudflared.exe is missing: node scripts\fetch-cloudflared.cjs' }

$files = "$rust\target\installer"
if (Test-Path $files) { Remove-Item $files -Recurse -Force }
New-Item -ItemType Directory "$files\bin" | Out-Null
Copy-Item "$rust\target\release\Blobi.exe", "$rust\target\release\blobi-hook.exe", "$repo\resources\license.txt" $files
Copy-Item $cloudflared "$files\bin"

if (-not $Out) {
  New-Item -ItemType Directory -Force "$rust\target\dist" | Out-Null
  $Out = "$rust\target\dist\Blobi-$(if ($Test) { 'Test-' })Setup-$version.exe"
}
$with = @("/DVERSION=$version", "/DFILES=$files", "/DASSETS=$repo\resources", "/DOUT=$Out", '/V2', '/WX', '/INPUTCHARSET', 'UTF8')
if ($Test) { $with += '/DTEST' }
& $makensis @with "$PSScriptRoot\blobi.nsi"
if ($LASTEXITCODE) { throw 'makensis failed' }
Remove-Item $files -Recurse -Force
Get-Item $Out | Select-Object FullName, Length
