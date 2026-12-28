param([int]$Id, [string]$Pick = '')
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class Menu {
  delegate bool Each(IntPtr window, IntPtr data);
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)]
  static extern IntPtr OpenDesktopW(string name, int flags, bool inherit, uint access);
  [DllImport("user32", SetLastError = true)] static extern bool SetThreadDesktop(IntPtr desktop);
  [DllImport("user32")] static extern bool EnumDesktopWindows(IntPtr desktop, Each each, IntPtr data);
  [DllImport("user32")] static extern int GetWindowThreadProcessId(IntPtr window, out int pid);
  [DllImport("user32", CharSet = CharSet.Unicode)]
  static extern int GetClassNameW(IntPtr window, StringBuilder name, int max);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMenuItemCount(IntPtr menu);
  [DllImport("user32")] static extern IntPtr GetSubMenu(IntPtr menu, int position);
  [DllImport("user32")] static extern uint GetMenuState(IntPtr menu, uint item, uint flags);
  [DllImport("user32", CharSet = CharSet.Unicode)]
  static extern int GetMenuStringW(IntPtr menu, uint item, StringBuilder text, int max, uint flags);
  const uint ByPosition = 0x400, Checked = 0x8, Separator = 0x800;
  const int Down = 0x28, Right = 0x27, Enter = 0x0D, Escape = 0x1B;

  static void Read(IntPtr menu, string before, List<string> lines) {
    for (int i = 0; i < GetMenuItemCount(menu); i++) {
      uint state = GetMenuState(menu, (uint)i, ByPosition);
      IntPtr inside = GetSubMenu(menu, i);
      if (inside == IntPtr.Zero && (state & Separator) != 0) continue;
      string name = before + Name(menu, i);
      if (inside != IntPtr.Zero) Read(inside, name + " > ", lines);
      else lines.Add(name + ((state & Checked) != 0 ? " (on)" : ""));
    }
  }
  static string Name(IntPtr menu, int i) {
    var text = new StringBuilder(200);
    GetMenuStringW(menu, (uint)i, text, 200, ByPosition);
    return text.ToString();
  }
  static void Press(IntPtr window, int key) {
    PostMessageW(window, 0x100, (IntPtr)key, IntPtr.Zero);
    Thread.Sleep(60);
  }
  public static string Close(int pid) {
    IntPtr desktop = OpenDesktopW("lyra-e2e", 0, false, 0x10000000);
    if (desktop == IntPtr.Zero || !SetThreadDesktop(desktop)) return "no desktop";
    for (int i = 0; i < 50; i++) {
      IntPtr window = Find(desktop, pid);
      if (window != IntPtr.Zero) { Press(window, Escape); return "closed"; }
      Thread.Sleep(100);
    }
    return "no menu";
  }
  static IntPtr Find(IntPtr desktop, int pid) {
    IntPtr found = IntPtr.Zero;
    EnumDesktopWindows(desktop, (window, _) => {
      var name = new StringBuilder(20);
      GetClassNameW(window, name, 20);
      GetWindowThreadProcessId(window, out int owner);
      if (owner == pid && name.ToString() == "#32768" && IsWindowVisible(window)) found = window;
      return true;
    }, IntPtr.Zero);
    return found;
  }
  static string Work(int pid, string pick) {
    IntPtr desktop = OpenDesktopW("lyra-e2e", 0, false, 0x10000000);
    if (desktop == IntPtr.Zero || !SetThreadDesktop(desktop)) return "no desktop";
    IntPtr window = IntPtr.Zero;
    for (int i = 0; i < 50 && window == IntPtr.Zero; i++) {
      window = Find(desktop, pid);
      Thread.Sleep(100);
    }
    if (window == IntPtr.Zero) return "no menu";
    IntPtr menu = SendMessageW(window, 0x1E1, IntPtr.Zero, IntPtr.Zero);
    var lines = new List<string>();
    Read(menu, "", lines);
    if (pick != "") {
      foreach (string wanted in pick.Split(" > ")) {
        int at = -1, steps = 0;
        for (int i = 0; i < GetMenuItemCount(menu) && at < 0; i++) {
          bool line = GetSubMenu(menu, i) == IntPtr.Zero && (GetMenuState(menu, (uint)i, ByPosition) & Separator) != 0;
          if (!line) steps++;
          if (!line && Name(menu, i) == wanted) at = i;
        }
        if (at < 0) return "no item " + wanted;
        IntPtr inside = GetSubMenu(menu, at);
        for (int i = menu == SendMessageW(window, 0x1E1, IntPtr.Zero, IntPtr.Zero) ? 0 : 1; i < steps; i++) Press(window, Down);
        Press(window, inside == IntPtr.Zero ? Enter : Right);
        if (inside != IntPtr.Zero) { menu = inside; Thread.Sleep(400); }
      }
    }
    return string.Join("\n", lines);
  }
  public static string Run(int pid, string pick) {
    string result = "";
    var thread = new Thread(() => { try { result = pick == "(close)" ? Close(pid) : Work(pid, pick); } catch (Exception e) { result = e.ToString(); } });
    thread.Start();
    thread.Join();
    return result;
  }
}
'@
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Menu]::Run($Id, $Pick)
