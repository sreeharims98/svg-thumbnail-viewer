<# Tests install.ps1 and uninstall.ps1 in a throwaway registry key and folder. #>
param([string]$Dll = (Join-Path $PSScriptRoot '..\dist\svg_thumbnails.dll'))
$ErrorActionPreference = 'Stop'
$clsid = '{7B0E6A52-3C1D-4F0B-9E57-2D8A41C6F3B9}'
$handler = '.svg\shellex\{E357FCCD-A995-4576-B01F-234630154E96}'
$id = "SvgThumbnailsTest-$([guid]::NewGuid())"
$root = "Software\$id\Classes"
$place = @{ InstallDir = (Join-Path $env:TEMP $id); ClassesRoot = $root }
$user = [Microsoft.Win32.Registry]::CurrentUser
$script:failed = 0
function Read-Default($path) { $k = $user.OpenSubKey("$root\$path"); if ($k) { $k.GetValue(''); $k.Close() } }
function Test-Key($path) { $k = $user.OpenSubKey("$root\$path"); if ($k) { $k.Close(); $true } else { $false } }
function Assert-That($name, $ok) { if ($ok) { "ok      $name" } else { "FAILED  $name"; $script:failed++ } }
Add-Type -Namespace T -Name Native -MemberDefinition '[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr LoadLibrary(string p); [DllImport("kernel32.dll")] public static extern bool FreeLibrary(IntPtr h);'
try {
    $dllPath = Join-Path $place.InstallDir 'svg_thumbnails.dll'

    & "$PSScriptRoot\install.ps1" -Dll $Dll @place 6>$null
    Assert-That 'install sets the handler' ((Read-Default $handler) -eq $clsid)
    Assert-That 'install points at the DLL' ((Read-Default "CLSID\$clsid\InprocServer32") -eq $dllPath)
    $loaded = [T.Native]::LoadLibrary($dllPath)
    Assert-That 'installed DLL loads' ($loaded -ne [IntPtr]::Zero)
    & "$PSScriptRoot\install.ps1" -Dll $Dll @place 6>$null
    Assert-That 'reinstall works while the DLL is in use' (Test-Path $dllPath)
    [void][T.Native]::FreeLibrary($loaded)
    & "$PSScriptRoot\uninstall.ps1" @place 6>$null
    Assert-That 'uninstall removes the class' (-not (Test-Key "CLSID\$clsid"))
    Assert-That 'uninstall removes the empty .svg key' (-not (Test-Key '.svg'))
    Assert-That 'uninstall removes the folder' (-not (Test-Path $place.InstallDir))

    $k = $user.CreateSubKey("$root\$handler"); $k.SetValue('', '{OTHER}'); $k.Close()
    $user.CreateSubKey("$root\.svg\OpenWithProgids").Close()
    & "$PSScriptRoot\install.ps1" -Dll $Dll @place 6>$null
    & "$PSScriptRoot\install.ps1" -Dll $Dll @place 6>$null
    Assert-That 'install replaces an existing handler' ((Read-Default $handler) -eq $clsid)
    & "$PSScriptRoot\uninstall.ps1" @place 6>$null
    Assert-That 'uninstall puts the old handler back' ((Read-Default $handler) -eq '{OTHER}')
    Assert-That 'uninstall keeps other .svg entries' (Test-Key '.svg\OpenWithProgids')
    & "$PSScriptRoot\uninstall.ps1" @place 6>$null
    Assert-That 'uninstalling twice is harmless' ((Read-Default $handler) -eq '{OTHER}')
} finally {
    $user.DeleteSubKeyTree("Software\$id", $false)
    if (Test-Path $place.InstallDir) { Remove-Item -Recurse -Force $place.InstallDir }
}
if ($script:failed) { "$script:failed failed"; exit 1 } else { 'All script checks passed' }
