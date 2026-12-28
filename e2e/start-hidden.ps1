param([string]$Program, [int]$Seconds = 240)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Hidden {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct Startup {
    public int cb; public string reserved; public string desktop; public string title;
    public int x, y, w, h, cw, ch, fill, flags; public short show, n; public IntPtr r, i, o, e;
  }
  [StructLayout(LayoutKind.Sequential)]
  struct Info { public IntPtr process, thread; public int pid, tid; }
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)]
  static extern IntPtr CreateDesktopW(string name, IntPtr a, IntPtr b, int flags, uint access, IntPtr security);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)]
  static extern bool CreateProcessW(string app, string line, IntPtr a, IntPtr b, bool inherit,
    uint flags, IntPtr env, string dir, ref Startup startup, out Info info);
  public static int Start(string program) {
    if (CreateDesktopW("lyra-e2e", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero) == IntPtr.Zero)
      throw new System.ComponentModel.Win32Exception();
    var startup = new Startup { desktop = "lyra-e2e" };
    startup.cb = Marshal.SizeOf(startup);
    const uint belowNormal = 0x4000;
    if (!CreateProcessW(program, null, IntPtr.Zero, IntPtr.Zero, false, belowNormal, IntPtr.Zero, null, ref startup, out Info info))
      throw new System.ComponentModel.Win32Exception();
    return info.pid;
  }
}
'@
$id = [Hidden]::Start($Program)
[Console]::Out.WriteLine($id)
try { Wait-Process -Id $id -Timeout $Seconds -ErrorAction SilentlyContinue }
finally { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
