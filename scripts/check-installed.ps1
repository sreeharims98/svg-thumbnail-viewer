<# Asks Windows for a thumbnail of every SVG in a folder, as Explorer does. #>
param([string]$Folder = (Join-Path $PSScriptRoot '..\samples'))
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IShellItemImageFactory { [PreserveSig] int GetImage(long size, int flags, out IntPtr bitmap); }
public static class ShellThumbnail {
    [StructLayout(LayoutKind.Sequential)] struct BITMAP { public int Type, Width, Height, Stride; public short Planes, Bits; public IntPtr Data; }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SHCreateItemFromParsingName(string path, IntPtr context, ref Guid id, [MarshalAs(UnmanagedType.Interface)] out IShellItemImageFactory item);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr handle);
    [DllImport("gdi32.dll")] static extern int GetObject(IntPtr handle, int size, out BITMAP info);
    public static string Get(string path) {
        Guid id = typeof(IShellItemImageFactory).GUID; IShellItemImageFactory item; IntPtr bitmap;
        int hr = SHCreateItemFromParsingName(path, IntPtr.Zero, ref id, out item);
        if (hr == 0) {
            hr = item.GetImage(((long)256 << 32) | 256, 8, out bitmap); // 8 = thumbnail only, never the icon
            if (hr == 0) { BITMAP info; GetObject(bitmap, Marshal.SizeOf(typeof(BITMAP)), out info); DeleteObject(bitmap); return "thumbnail " + info.Width + " x " + info.Height; }
        }
        return "no thumbnail (0x" + hr.ToString("X8") + ")";
    }
}
'@
Get-ChildItem -LiteralPath (Resolve-Path $Folder).Path -Filter *.svg |
    ForEach-Object { '{0,-24} {1}' -f $_.Name, [ShellThumbnail]::Get($_.FullName) }
