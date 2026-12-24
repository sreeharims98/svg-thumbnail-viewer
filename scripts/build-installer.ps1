<#
Builds dist\SvgThumbnails-Setup-<version>.exe from dist\svg_thumbnails.dll.
Needs Inno Setup 6: winget install JRSoftware.InnoSetup
-OutputDir and -Define are for test-installer.ps1.
#>
param(
    [string]$OutputDir = (Join-Path $PSScriptRoot '..\dist'),
    [string[]]$Define = @()
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path

$iscc = @((Get-Command iscc -ErrorAction SilentlyContinue).Source) + @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 was not found. Install it with: winget install JRSoftware.InnoSetup' }

$version = [regex]::Match((Get-Content -Raw (Join-Path $root 'Cargo.toml')), '(?m)^version = "([^"]+)"').Groups[1].Value
& $iscc /Qp "/DAppVersion=$version" @($Define | ForEach-Object { "/D$_" }) "/O$OutputDir" (Join-Path $root 'installer\svg-thumbnails.iss') | Out-Host
if ($LASTEXITCODE) { throw "Inno Setup failed with exit code $LASTEXITCODE" }
Get-Item (Join-Path $OutputDir "SvgThumbnails-Setup-$version.exe")
