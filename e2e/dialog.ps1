param([int]$Id, [string]$Press)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$forms = [System.Windows.Automation.AutomationElement].Assembly.Location
$types = [System.Windows.Automation.TreeScope].Assembly.Location
Add-Type -ReferencedAssemblies $forms, $types, System.Collections, System.Threading, System.Threading.Thread, System.Runtime.InteropServices, Microsoft.Win32.Primitives, System.ComponentModel.Primitives -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Automation;
public static class Dialog {
  delegate bool Each(IntPtr window, IntPtr data);
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)]
  static extern IntPtr OpenDesktopW(string name, int flags, bool inherit, uint access);
  [DllImport("user32", SetLastError = true)] static extern bool SetThreadDesktop(IntPtr desktop);
  [DllImport("user32")] static extern bool EnumDesktopWindows(IntPtr desktop, Each each, IntPtr data);
  [DllImport("user32")] static extern int GetWindowThreadProcessId(IntPtr window, out int pid);
  [DllImport("user32", CharSet = CharSet.Unicode)]
  static extern int GetClassNameW(IntPtr window, StringBuilder name, int max);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);

  static List<IntPtr> Find(IntPtr desktop, int pid) {
    var found = new List<IntPtr>();
    EnumDesktopWindows(desktop, (window, _) => {
      var name = new StringBuilder(20);
      GetClassNameW(window, name, 20);
      GetWindowThreadProcessId(window, out int owner);
      if (owner == pid && name.ToString() == "#32770" && IsWindowVisible(window)) found.Add(window);
      return true;
    }, IntPtr.Zero);
    return found;
  }
  static string Work(int pid, string press) {
    IntPtr desktop = OpenDesktopW("lyra-e2e", 0, false, 0x10000000);
    if (desktop == IntPtr.Zero || !SetThreadDesktop(desktop)) return "no desktop";
    var windows = new List<IntPtr>();
    for (int i = 0; i < 50 && windows.Count == 0; i++) {
      Thread.Sleep(100);
      windows = Find(desktop, pid);
    }
    if (windows.Count != 1) return windows.Count + " dialogs";
    var lines = new List<string>();
    AutomationElement button = null;
    foreach (AutomationElement part in AutomationElement.FromHandle(windows[0])
        .FindAll(TreeScope.Descendants, Condition.TrueCondition)) {
      lines.Add(part.Current.Name);
      if (part.Current.ControlType == ControlType.Button && part.Current.Name == press) button = part;
    }
    if (button == null) return "no button " + press + " in:\n" + string.Join("\n", lines);
    PostMessageW((IntPtr)button.Current.NativeWindowHandle, 0xF5, IntPtr.Zero, IntPtr.Zero);
    return string.Join("\n", lines);
  }
  public static string Run(int pid, string press) {
    string result = "";
    var thread = new Thread(() => { try { result = Work(pid, press); } catch (Exception e) { result = e.ToString(); } });
    thread.Start();
    thread.Join();
    return result;
  }
}
'@
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Dialog]::Run($Id, $Press)
