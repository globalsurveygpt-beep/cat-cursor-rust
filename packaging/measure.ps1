# How much work an app gives the computer: at rest, while the pointer moves, and with the settings open.
#   packaging/measure.ps1 "dist/Cat Cursor.exe"
param([string]$App)
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Mouse {
  [DllImport("user32.dll")] static extern void mouse_event(int flags, int x, int y, int data, IntPtr extra);
  public static void Circle(double seconds) {
    var w = System.Diagnostics.Stopwatch.StartNew();
    while (w.Elapsed.TotalSeconds < seconds) { double t = w.Elapsed.TotalSeconds * 3; mouse_event(0x8001, (int)(32768 + 14000 * Math.Cos(t)), (int)(32768 + 14000 * Math.Sin(t)), 0, IntPtr.Zero); Thread.Sleep(8); }
  }
}
'@
$exe = (Resolve-Path $App).Path; $name = [IO.Path]::GetFileNameWithoutExtension($exe)
function All { @(Get-Process $name -ErrorAction SilentlyContinue) }
function Work { (All | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum }
function Rate($what, [scriptblock]$do) { $a = Work; $w = [Diagnostics.Stopwatch]::StartNew(); & $do; "{0,-22} {1,6:N1} % of one core" -f $what, (100 * ((Work) - $a) / $w.Elapsed.TotalSeconds) }
$w = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $exe -ArgumentList "--background" -PassThru; Start-Sleep 5
"{0}: {1:N1} s of work to start" -f $App, (Work)
Rate 'standing still' { Start-Sleep 6 }
Rate 'running after the mouse' { [Mouse]::Circle(6) }
"{0,-22} {1,6:N1} MB" -f 'memory', ((All | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)
Start-Process $exe -Wait; Start-Sleep 4                     # a second start opens the settings
Rate 'settings open' { Start-Sleep 5 }
"{0,-22} {1,6:N1} MB" -f 'memory with settings', ((All | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)
Stop-Process $p -Force; Start-Sleep 2; All | Stop-Process -Force
