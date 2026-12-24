<# Builds a copy of the installer that uses a throwaway registry key and folder, and tests it. #>
$ErrorActionPreference = 'Stop'
$clsid = '{7B0E6A52-3C1D-4F0B-9E57-2D8A41C6F3B9}'
$handler = '.svg\shellex\{E357FCCD-A995-4576-B01F-234630154E96}'
$id = "SvgThumbnailsTest-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$root = "Software\$id\Classes"
$work = Join-Path $env:TEMP $id
$app = Join-Path $work 'app'
$appsEntry = "Software\Microsoft\Windows\CurrentVersion\Uninstall\${id}_is1"
$user = [Microsoft.Win32.Registry]::CurrentUser
$script:failed = 0
function Read-Default($path) { $k = $user.OpenSubKey("$root\$path"); if ($k) { $k.GetValue(''); $k.Close() } }
function Test-Key($path) { $k = $user.OpenSubKey($path); if ($k) { $k.Close(); $true } else { $false } }
function Assert-That($name, $ok) { if ($ok) { "ok      $name" } else { "FAILED  $name"; $script:failed++ } }
function Install-App {
    $p = Start-Process $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$work\install.log`"" -Wait -PassThru
    if ($p.ExitCode) { throw "Setup failed with exit code $($p.ExitCode)" }
}
function Uninstall-App {
    $p = Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    if ($p.ExitCode) { throw "Uninstall failed with exit code $($p.ExitCode)" }
    # The uninstaller finishes from a copy of itself, so give the folder a moment to go.
    for ($i = 0; $i -lt 40 -and (Test-Path $app); $i++) { Start-Sleep -Milliseconds 250 }
}
Add-Type -Namespace T -Name Native -MemberDefinition '[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr LoadLibrary(string p); [DllImport("kernel32.dll")] public static extern bool FreeLibrary(IntPtr h);'
$loaded = @()
try {
    New-Item -ItemType Directory $work | Out-Null
    $setup = (& "$PSScriptRoot\build-installer.ps1" -OutputDir $work -Define "ClassesRoot=$root", "InstallDir=$app", "AppKey=$id").FullName
    $dll = "$app\svg_thumbnails.dll"
    $expected = (Get-FileHash "$PSScriptRoot\..\dist\svg_thumbnails.dll").Hash

    Install-App
    Assert-That 'install copies the DLL' ((Get-FileHash $dll).Hash -eq $expected)
    Assert-That 'install includes both license files' ((Test-Path "$app\LICENSE.txt") -and (Test-Path "$app\THIRD-PARTY-NOTICES.txt"))
    Assert-That 'install points at the DLL' ((Read-Default "CLSID\$clsid\InprocServer32") -eq $dll)
    Assert-That 'install sets the handler' ((Read-Default $handler) -eq $clsid)
    Assert-That 'install appears in Settings > Apps' (Test-Key $appsEntry)

    $loaded += [T.Native]::LoadLibrary($dll)
    Set-Content "$app\marker" 'x'
    Install-App
    Assert-That 'update works while the DLL is in use' (($loaded[0] -ne [IntPtr]::Zero) -and (Get-FileHash $dll).Hash -eq $expected)
    Remove-Item "$app\marker"
    $loaded += [T.Native]::LoadLibrary($dll)
    Uninstall-App
    Assert-That 'uninstall removes the folder while the DLL is in use' (-not (Test-Path $app))
    Assert-That 'uninstall removes the class' (-not (Test-Key "$root\CLSID\$clsid"))
    Assert-That 'uninstall removes the empty .svg key' (-not (Test-Key "$root\.svg"))
    Assert-That 'uninstall removes the Settings > Apps entry' (-not (Test-Key $appsEntry))

    # An older copy put there by install.ps1, over a handler from another program.
    $k = $user.CreateSubKey("$root\$handler"); $k.SetValue('', '{OTHER}'); $k.Close()
    $user.CreateSubKey("$root\.svg\OpenWithProgids").Close()
    & "$PSScriptRoot\install.ps1" -InstallDir $app -ClassesRoot $root 6>$null
    Install-App
    Assert-That 'install takes over from install.ps1' ((Read-Default $handler) -eq $clsid)
    Uninstall-App
    Assert-That 'uninstall puts the old handler back' ((Read-Default $handler) -eq '{OTHER}')
    Assert-That 'uninstall keeps other .svg entries' (Test-Key "$root\.svg\OpenWithProgids")
    Assert-That 'uninstall removes the folder again' (-not (Test-Path $app))
} finally {
    $loaded | ForEach-Object { [void][T.Native]::FreeLibrary($_) }
    if (Test-Path "$app\unins000.exe") { Uninstall-App }
    $user.DeleteSubKeyTree("Software\$id", $false)
    if (Test-Path $work) { Remove-Item -Recurse -Force $work }
}
if ($script:failed) { "$script:failed failed"; exit 1 } else { 'All installer checks passed' }
