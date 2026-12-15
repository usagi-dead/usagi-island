param(
    [string]$ExePath = "$PSScriptRoot\target\release\usagi-island.exe",
    [string]$IcoPath = "$PSScriptRoot\logo.ico"
)

$code = @"
using System;
using System.IO;
using System.Runtime.InteropServices;

public static class IconEmbedder {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr BeginUpdateResourceW(string pFileName, bool bDeleteExistingResources);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool UpdateResourceW(IntPtr hUpdate, IntPtr lpType, IntPtr lpName, ushort wLanguage, byte[] lpData, uint cbData);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EndUpdateResourceW(IntPtr hUpdate, bool fDiscard);

    public static void Embed(string exePath, string icoPath) {
        byte[] ico = File.ReadAllBytes(icoPath);
        if (ico.Length < 6) throw new Exception("Invalid ICO file");
        ushort count = BitConverter.ToUInt16(ico, 4);
        if (count == 0) throw new Exception("ICO has no images");

        IntPtr hUpdate = BeginUpdateResourceW(exePath, false);
        if (hUpdate == IntPtr.Zero) throw new Exception("BeginUpdateResourceW failed: " + Marshal.GetLastWin32Error());

        try {
            byte[] grp = new byte[6 + count * 14];
            Buffer.BlockCopy(ico, 0, grp, 0, 6);

            for (ushort i = 0; i < count; i++) {
                int entryOff = 6 + i * 16;
                uint size = BitConverter.ToUInt32(ico, entryOff + 8);
                uint imgOff = BitConverter.ToUInt32(ico, entryOff + 12);

                byte[] img = new byte[size];
                Buffer.BlockCopy(ico, (int)imgOff, img, 0, (int)size);

                ushort id = (ushort)(i + 1);
                if (!UpdateResourceW(hUpdate, (IntPtr)3, (IntPtr)id, 0, img, size))
                    throw new Exception("UpdateResourceW(RT_ICON) failed: " + Marshal.GetLastWin32Error());

                int grpOff = 6 + i * 14;
                Buffer.BlockCopy(ico, entryOff, grp, grpOff, 12);
                grp[grpOff + 12] = (byte)(id & 0xFF);
                grp[grpOff + 13] = (byte)((id >> 8) & 0xFF);
            }

            if (!UpdateResourceW(hUpdate, (IntPtr)14, (IntPtr)1, 0, grp, (uint)grp.Length))
                throw new Exception("UpdateResourceW(RT_GROUP_ICON) failed: " + Marshal.GetLastWin32Error());

            if (!EndUpdateResourceW(hUpdate, false))
                throw new Exception("EndUpdateResourceW failed: " + Marshal.GetLastWin32Error());
        } catch {
            EndUpdateResourceW(hUpdate, true);
            throw;
        }
    }
}
"@

Add-Type -TypeDefinition $code
[IconEmbedder]::Embed($ExePath, $IcoPath)
Write-Host "Successfully embedded $IcoPath into $ExePath"
