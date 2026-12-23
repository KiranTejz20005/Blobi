<#
.SYNOPSIS
  Downloads cloudflared.exe, which the phone's public link uses, into installer\bin.
#>
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
New-Item -ItemType Directory -Force "$PSScriptRoot\bin" | Out-Null
$to = "$PSScriptRoot\bin\cloudflared.exe"
Invoke-WebRequest -UseBasicParsing 'https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe' -OutFile "$to.part"
Move-Item -Force "$to.part" $to
Get-Item $to | Select-Object FullName, Length
