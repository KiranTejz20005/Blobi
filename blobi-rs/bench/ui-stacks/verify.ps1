<#  Shows a click-through two-colour backdrop, starts one candidate on top of it
    and captures the 800x450 test area closed and open. Proves (or disproves)
    per-pixel transparency and that every candidate draws the same scene.
    .\verify.ps1 -Exe target\release\ui-d2d.exe -ExeArgs '--soft' -Out C:\temp\soft #>
param([Parameter(Mandatory)][string]$Exe, [string]$ExeArgs = '', [Parameter(Mandatory)][string]$Out, [double]$Warm = 2)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Windows.Forms; using System.Runtime.InteropServices;
public class Backdrop : Form {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetLayeredWindowAttributes(IntPtr h, uint key, byte a, uint f);
  protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); SetLayeredWindowAttributes(Handle, 0, 255, 2); }
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x08000000|0x80|0x20|0x80000|0x8; return p; } }
  public Backdrop(int x) { FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.Manual;
    Bounds = new Rectangle(x, 0, 800, 450); BackColor = Color.Magenta; ShowInTaskbar = false; }
  protected override void OnPaint(PaintEventArgs e) { e.Graphics.FillRectangle(Brushes.Lime, 400, 0, 400, 450); }
}
'@
[void][Backdrop]::SetProcessDPIAware()
$x = [int](([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width - 800) / 2)
$form = New-Object Backdrop $x
$mag = [System.Drawing.Color]::FromArgb(255, 255, 0, 255).ToString(); $lime = [System.Drawing.Color]::FromArgb(255, 0, 255, 0).ToString()
$form.Show()
function Wait-Pumped([double]$s) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $s) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 15 } }
function Save-Shot([string]$name) {
  $b = New-Object System.Drawing.Bitmap 800, 450
  $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, 0, 0, 0, $b.Size); $g.Dispose()
  $b.Save("$Out-$name.png"); 
  # (5,440) is outside the body in both states; (22,2) is inside its bounding
  # box when open but outside the rounded corner.
  $r = @(@(5, 440), @(790, 440), @(22, 2)) | ForEach-Object { $b.GetPixel($_[0], $_[1]).ToString() }
  $seen = $b.GetPixel(300, 20).ToString()     # inside the pill and the open body
  $ok = $r[0] -eq $mag -and $r[1] -eq $lime -and $r[2] -eq $mag -and $seen -ne $mag
  "$name  transparent outside and drawn inside: $ok"; $b.Dispose()
}
$fg = Add-Type -PassThru -Name Fg -Namespace N -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();'
$before = $fg::GetForegroundWindow()
$p = Start-Process $Exe -ArgumentList "--timeline closed:$($Warm + 1),open:2.5 --stats `"$Out.json`" $ExeArgs" -PassThru
try {
  Wait-Pumped $Warm; Save-Shot 'closed'
  Wait-Pumped 2.6; Save-Shot 'open'
  if ($fg::GetForegroundWindow() -ne $before) { 'NOTE: the foreground window changed during the test' }
  if (-not $p.WaitForExit(6000)) { 'did not exit by itself'; Stop-Process -Id $p.Id }
  "exit code $($p.ExitCode)"
} finally { $form.Close() }
if (Test-Path "$Out.json") { Get-Content "$Out.json" }
