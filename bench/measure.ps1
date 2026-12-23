<#
.SYNOPSIS
  Memory, CPU and (optionally) GPU use of a process and all of its descendants.

.DESCRIPTION
  Give it a running PID or an exe to start. Each schedule entry is
  name:startSecond:cpuSeconds, counted from the start of the root process
  (or from now, with -FromNow, for a process that has been up for a while).
  At startSecond the memory of the whole tree is read, then CPU is measured
  over the next cpuSeconds, then peak working set is read again.

  CPU is percent of ONE logical core: 100 = one core fully busy, 1200 = all of
  a 12-thread CPU. It comes from QueryProcessCycleTime (TSC cycles), because
  GetProcessTimes only has 15.6 ms resolution and misses short wake-ups;
  cpuTimesPct is the GetProcessTimes value for cross-checking.

  Nothing here trims a working set unless you pass -Trim, and then the trimmed
  numbers are added as separate fields after everything else was read.

  "contended" is true when a compiler was running at the start or end of that
  entry; do not quote CPU or frame times from a contended entry.

.EXAMPLE
  .\measure.ps1 -ExePath .\app.exe                       # idle: settle 15 s, CPU 30 s
  .\measure.ps1 -ProcessId 1234 -FromNow -Schedule 'open:0:10'
  .\measure.ps1 -ExePath .\app.exe -Schedule 'idle:15:30,anim:50:10' -Json out.json
#>
[CmdletBinding(DefaultParameterSetName = 'Exe')]
param(
  [Parameter(Mandatory, ParameterSetName = 'Pid')][int]$ProcessId,
  [Parameter(Mandatory, ParameterSetName = 'Exe')][string]$ExePath,
  [Parameter(ParameterSetName = 'Exe')][string]$ExeArgs = '',
  [Parameter(ParameterSetName = 'Pid')][switch]$FromNow,
  [string]$Schedule = 'idle:15:30',
  [switch]$Gpu,          # adds GPU engine and GPU memory counters (they cost CPU: use a separate run)
  [switch]$Trim,
  [switch]$WaitQuiet,    # wait until no compiler is running before starting
  [switch]$KeepRunning,  # do not stop the exe this script started
  [string]$Json
)
$ErrorActionPreference = 'Stop'
$compilers = 'cargo', 'rustc', 'link', 'cl', 'lld-link', 'rust-lld', 'clang', 'clang-cl', 'MSBuild', 'cargo-clippy', 'clippy-driver'

if (-not ('BlobiBench.Native' -as [type])) {
  Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
namespace BlobiBench {
  public class Proc { public int Pid, Parent, Threads; public string Name; }
  public class Mem { public double Ws, PrivateWs, PrivateBytes, PeakWs; public uint Gdi, User; public int Handles; }
  public static class Native {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct PE { public uint size, usage, pid; public IntPtr heap; public uint module, threads, parent; public int pri; public uint flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string exe; }
    [StructLayout(LayoutKind.Sequential)] struct PMC { public uint cb, faults; public UIntPtr peakWs, ws, a, b, c, d, pagefile, peakPagefile, privateUsage, privateWs; public ulong sharedCommit; }
    [DllImport("kernel32")] static extern IntPtr CreateToolhelp32Snapshot(uint f, uint p);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool Process32FirstW(IntPtr h, ref PE e);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool Process32NextW(IntPtr h, ref PE e);
    [DllImport("kernel32", SetLastError = true)] static extern IntPtr OpenProcess(uint a, bool i, int p);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32")] static extern bool GetProcessHandleCount(IntPtr h, out int n);
    [DllImport("kernel32", EntryPoint = "K32GetProcessMemoryInfo", SetLastError = true)] static extern bool GetMem(IntPtr h, ref PMC m, uint cb);
    [DllImport("kernel32")] static extern bool QueryProcessCycleTime(IntPtr h, out ulong c);
    [DllImport("kernel32")] static extern bool GetProcessTimes(IntPtr h, out long c, out long e, out long k, out long u);
    [DllImport("kernel32")] static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
    [DllImport("kernel32", EntryPoint = "K32EmptyWorkingSet")] static extern bool Empty(IntPtr h);
    [DllImport("user32")] static extern uint GetGuiResources(IntPtr h, uint f);
    const uint Q = 0x1000, QV = 0x1010;
    public static List<Proc> All() {
      var l = new List<Proc>(); var h = CreateToolhelp32Snapshot(2, 0); var e = new PE(); e.size = (uint)Marshal.SizeOf(typeof(PE));
      for (bool ok = Process32FirstW(h, ref e); ok; ok = Process32NextW(h, ref e)) l.Add(new Proc { Pid = (int)e.pid, Parent = (int)e.parent, Threads = (int)e.threads, Name = e.exe });
      CloseHandle(h); return l;
    }
    public static long Created(int pid) { var h = OpenProcess(Q, false, pid); if (h == IntPtr.Zero) return 0; long c, e, k, u; GetProcessTimes(h, out c, out e, out k, out u); CloseHandle(h); return c; }
    // Descendants by parent id; a recycled parent id is rejected because a child cannot predate its parent.
    public static List<Proc> Tree(int root) {
      var all = All(); var r = all.FindAll(p => p.Pid == root);
      for (int i = 0; i < r.Count; i++) { long t = Created(r[i].Pid); foreach (var p in all) if (p.Parent == r[i].Pid && p.Pid != r[i].Pid && !r.Contains(p) && Created(p.Pid) >= t) r.Add(p); }
      return r;
    }
    public static Mem Memory(int pid) {
      var h = OpenProcess(QV, false, pid); if (h == IntPtr.Zero) h = OpenProcess(Q, false, pid); if (h == IntPtr.Zero) return null;
      var m = new PMC(); m.cb = (uint)Marshal.SizeOf(typeof(PMC));
      if (!GetMem(h, ref m, m.cb)) { int e = Marshal.GetLastWin32Error(); CloseHandle(h); throw new System.ComponentModel.Win32Exception(e); }
      var o = new Mem { Ws = (double)m.ws, PrivateWs = (double)m.privateWs, PrivateBytes = (double)m.privateUsage, PeakWs = (double)m.peakWs, Gdi = GetGuiResources(h, 0), User = GetGuiResources(h, 1) };
      GetProcessHandleCount(h, out o.Handles); CloseHandle(h); return o;
    }
    public static double[] Cpu(int pid) { // cycles, seconds of kernel+user time
      var h = OpenProcess(Q, false, pid); if (h == IntPtr.Zero) return null; ulong c; long a, b, k, u;
      QueryProcessCycleTime(h, out c); GetProcessTimes(h, out a, out b, out k, out u); CloseHandle(h); return new double[] { c, (k + u) / 1e7 };
    }
    public static double SystemBusySeconds() { long i, k, u; GetSystemTimes(out i, out k, out u); return (k + u - i) / 1e7; }
    public static bool Trim(int pid) { var h = OpenProcess(0x1F0FFF, false, pid); if (h == IntPtr.Zero) return false; bool ok = Empty(h); CloseHandle(h); return ok; }
  }
}
'@
}
$N = [BlobiBench.Native]
$tscHz = 1e6 * (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz'
$MB = 1MB

function Get-Compilers { @(Get-Process -Name $compilers -ErrorAction SilentlyContinue | ForEach-Object ProcessName | Sort-Object -Unique) }
function Read-Memory($tree) {
  $s = [ordered]@{ wsMB = 0.0; privateWsMB = 0.0; privateBytesMB = 0.0; peakWsMB = 0.0; processes = 0; threads = 0; handles = 0; gdi = 0; user = 0 }
  foreach ($p in $tree) {
    $m = $N::Memory($p.Pid); if ($null -eq $m) { continue }
    $s.wsMB += $m.Ws / $MB; $s.privateWsMB += $m.PrivateWs / $MB; $s.privateBytesMB += $m.PrivateBytes / $MB; $s.peakWsMB += $m.PeakWs / $MB
    $s.processes++; $s.threads += $p.Threads; $s.handles += $m.Handles; $s.gdi += $m.Gdi; $s.user += $m.User
  }
  $s
}
function Read-Cpu($tree) { $h = @{}; foreach ($p in $tree) { $c = $N::Cpu($p.Pid); if ($c) { $h[$p.Pid] = $c } }; $h }
function Read-Gpu($ids, [int]$samples) {
  # Sum per engine type over the tree; report the mean of the samples.
  $paths = foreach ($i in $ids) { "\GPU Engine(pid_${i}_*)\Utilization Percentage"; "\GPU Process Memory(pid_${i}_*)\Dedicated Usage"; "\GPU Process Memory(pid_${i}_*)\Shared Usage" }
  $r = [ordered]@{}
  try { $sets = @(Get-Counter $paths -MaxSamples $samples -SampleInterval 1 -ErrorAction SilentlyContinue) } catch { return $r }
  foreach ($c in $sets.CounterSamples) {
    if ($c.Path -match 'engtype_([a-z0-9 _]+)\)') { $k = 'gpu_' + ($Matches[1] -replace ' ', '') + '_pct' }
    elseif ($c.Path -match 'dedicated usage') { $k = 'gpuDedicatedMB' } elseif ($c.Path -match 'shared usage') { $k = 'gpuSharedMB' } else { continue }
    $v = $c.CookedValue; if ($k -like '*MB') { $v /= $MB }
    $r[$k] = [double]$r[$k] + $v / $samples
  }
  $r
}

if ($WaitQuiet) { while (Get-Compilers) { Start-Sleep 3 } }
$started = $null
if ($PSCmdlet.ParameterSetName -eq 'Exe') {
  $ExePath = (Resolve-Path $ExePath).Path
  $sp = @{ FilePath = $ExePath; PassThru = $true; WorkingDirectory = (Split-Path $ExePath) }
  if ($ExeArgs) { $sp.ArgumentList = $ExeArgs }
  $started = Start-Process @sp
  $null = $started.Handle          # keeps the exit code readable
  $ProcessId = $started.Id
}
$created = $N::Created($ProcessId)
if (-not $created) { throw "process $ProcessId is not running or not readable" }
$origin = if ($FromNow) { [DateTime]::UtcNow } else { [DateTime]::FromFileTimeUtc($created) }
$out = [ordered]@{ exe = $(if ($ExePath) { $ExePath } else { (Get-Process -Id $ProcessId).Path }); args = $ExeArgs; pid = $ProcessId; when = (Get-Date -Format s); tscMHz = $tscHz / 1e6; phases = [ordered]@{} }
if ($out.exe) { $out.exeMB = (Get-Item $out.exe).Length / $MB }
try {
  foreach ($e in $Schedule -split ',') {
    $name, $at, $secs = $e -split ':'
    $wait = [double]$at - ([DateTime]::UtcNow - $origin).TotalSeconds
    if ($wait -gt 0) { Start-Sleep -Milliseconds ([int]($wait * 1000)) }
    $comp = @(Get-Compilers)
    $tree = $N::Tree($ProcessId)
    if ($tree.Count -eq 0) { throw "process $ProcessId exited before '$name'" }
    $r = Read-Memory $tree
    $r.atSecond = ([DateTime]::UtcNow - $origin).TotalSeconds
    if ([double]$secs -gt 0) {
      $a = Read-Cpu $tree; $busy = $N::SystemBusySeconds(); $sw = [Diagnostics.Stopwatch]::StartNew()
      if ($Gpu) { $g = Read-Gpu ($tree | ForEach-Object Pid) ([int]$secs) } else { Start-Sleep -Milliseconds ([int]([double]$secs * 1000)) }
      $tree2 = $N::Tree($ProcessId)
      $b = Read-Cpu $tree2; $dt = $sw.Elapsed.TotalSeconds; $busy = $N::SystemBusySeconds() - $busy
      $cy = 0.0; $ct = 0.0
      foreach ($k in $b.Keys) { $p0 = if ($a.ContainsKey($k)) { $a[$k] } else { 0.0, 0.0 }; $cy += $b[$k][0] - $p0[0]; $ct += $b[$k][1] - $p0[1] }
      $r.cpuPct = 100 * $cy / ($tscHz * $dt)
      $r.cpuTimesPct = 100 * $ct / $dt
      $r.cpuSeconds = $dt
      $r.restOfSystemCpuPct = 100 * $busy / $dt - $r.cpuTimesPct
      $m2 = Read-Memory $tree2
      $r.peakWsMB = $m2.peakWsMB; $r.wsEndMB = $m2.wsMB; $r.privateBytesEndMB = $m2.privateBytesMB
      if ($Gpu) { foreach ($k in $g.Keys) { $r[$k] = $g[$k] } }
    }
    $comp += @(Get-Compilers)
    $r.compilers = @($comp | Sort-Object -Unique) -join ' '
    $r.contended = [bool]$r.compilers
    $out.phases[$name] = $r
  }
  if ($Trim) {
    $tree = $N::Tree($ProcessId); foreach ($p in $tree) { $null = $N::Trim($p.Pid) }
    Start-Sleep 3; $m = Read-Memory ($N::Tree($ProcessId))
    $out.afterTrim = [ordered]@{ wsMB = $m.wsMB; privateWsMB = $m.privateWsMB; privateBytesMB = $m.privateBytesMB }
  }
} finally {
  # Only ever stops a process this script started.
  if ($started -and -not $KeepRunning -and -not $started.HasExited) {
    foreach ($p in ($N::Tree($started.Id) | Sort-Object Pid -Descending)) { Stop-Process -Id $p.Pid -Force -ErrorAction SilentlyContinue }
  }
}
$text = $out | ConvertTo-Json -Depth 5
if ($Json) { [IO.File]::WriteAllText($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Json), $text) } else { $text }
