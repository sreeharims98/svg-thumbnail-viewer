<# Removes SVG thumbnails for the current Windows user. #>
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\SvgThumbnails'),
    [string]$ClassesRoot = 'Software\Classes'
)
$ErrorActionPreference = 'Stop'
$clsid = '{7B0E6A52-3C1D-4F0B-9E57-2D8A41C6F3B9}'
$thumbnailHandler = '{E357FCCD-A995-4576-B01F-234630154E96}'
$user = [Microsoft.Win32.Registry]::CurrentUser

$previous = $null
$class = $user.OpenSubKey("$ClassesRoot\CLSID\$clsid")
if ($class) { $previous = $class.GetValue('PreviousHandler'); $class.Close() }

$handlerPath = "$ClassesRoot\.svg\shellex\$thumbnailHandler"
$handler = $user.OpenSubKey($handlerPath, $true)
if ($handler) {
    $current = $handler.GetValue('')
    if ($current -eq $clsid -and $previous) { $handler.SetValue('', $previous) }
    $handler.Close()
    if ($current -eq $clsid -and -not $previous) {
        $user.DeleteSubKey($handlerPath)
        # Remove the parent keys too, but only if nothing else uses them.
        foreach ($path in "$ClassesRoot\.svg\shellex", "$ClassesRoot\.svg") {
            $key = $user.OpenSubKey($path)
            $empty = $key.SubKeyCount -eq 0 -and $key.ValueCount -eq 0
            $key.Close()
            if (-not $empty) { break }
            $user.DeleteSubKey($path)
        }
    }
}
$user.DeleteSubKeyTree("$ClassesRoot\CLSID\$clsid", $false)

Add-Type -Namespace SvgThumbnails -Name Shell -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b);'
[SvgThumbnails.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)

if (Test-Path -LiteralPath $InstallDir) {
    $inUse = $false
    Get-ChildItem -LiteralPath $InstallDir -File |
        Where-Object { $_.Name -eq 'svg_thumbnails.dll' -or $_.Name -like 'svg_thumbnails.*.old' } |
        ForEach-Object { try { Remove-Item -LiteralPath $_.FullName -Force } catch { $inUse = $true } }
    if ($inUse) {
        Write-Warning "Windows is still using a file in $InstallDir. Run this again after signing out and in."
    } elseif (-not (Get-ChildItem -LiteralPath $InstallDir -Force)) {
        Remove-Item -LiteralPath $InstallDir
    }
}
Write-Host 'SVG thumbnails are turned off for your account.'
