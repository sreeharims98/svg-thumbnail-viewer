<#
Installs SVG thumbnails for the current Windows user. No administrator rights needed.
-ClassesRoot and -InstallDir exist so that test-scripts.ps1 can use a throwaway place.
#>
param(
    [string]$Dll = (Join-Path $PSScriptRoot '..\dist\svg_thumbnails.dll'),
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\SvgThumbnails'),
    [string]$ClassesRoot = 'Software\Classes'
)
$ErrorActionPreference = 'Stop'
$clsid = '{7B0E6A52-3C1D-4F0B-9E57-2D8A41C6F3B9}'
$thumbnailHandler = '{E357FCCD-A995-4576-B01F-234630154E96}'
$user = [Microsoft.Win32.Registry]::CurrentUser

if (-not (Test-Path -LiteralPath $Dll)) { throw "Not found: $Dll. Build it first (see README.md)." }

# Windows lets a DLL in use be renamed but not replaced, so move the old one aside.
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Get-ChildItem -LiteralPath $InstallDir -Filter 'svg_thumbnails.*.old' |
    ForEach-Object { try { Remove-Item -LiteralPath $_.FullName -Force } catch { } }
$target = Join-Path $InstallDir 'svg_thumbnails.dll'
if (Test-Path -LiteralPath $target) {
    Move-Item -LiteralPath $target (Join-Path $InstallDir "svg_thumbnails.$([guid]::NewGuid()).old")
}
Copy-Item -LiteralPath $Dll $target

$class = $user.CreateSubKey("$ClassesRoot\CLSID\$clsid")
$class.SetValue('', 'SVG Thumbnails')
$server = $class.CreateSubKey('InprocServer32')
$server.SetValue('', $target)
$server.SetValue('ThreadingModel', 'Apartment')
$server.Close()

# Remember any handler you already had, so uninstalling can put it back.
$handler = $user.CreateSubKey("$ClassesRoot\.svg\shellex\$thumbnailHandler")
$previous = $handler.GetValue('')
if ($previous -and $previous -ne $clsid) { $class.SetValue('PreviousHandler', $previous) }
$handler.SetValue('', $clsid)
$handler.Close()
$class.Close()

Add-Type -Namespace SvgThumbnails -Name Shell -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b);'
[SvgThumbnails.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
Write-Host "Installed to $target"
