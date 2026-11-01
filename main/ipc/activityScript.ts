/** The PowerShell loop behind activity.ts: one line of JSON every 1.5 s. */
export const ACTIVITY_SCRIPT = String.raw`[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.UI.Notifications.Management.UserNotificationListener,Windows.UI.Notifications,ContentType=WindowsRuntime]
$null = [Windows.UI.Notifications.UserNotification,Windows.UI.Notifications,ContentType=WindowsRuntime]
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq ('IAsyncOperation' + [char]96 + '1') })[0]
function Await($op, $type) {
  $t = $asTask.MakeGenericMethod($type).Invoke($null, @($op))
  if (-not $t.Wait(4000)) { return $null }
  return $t.Result
}
$listener = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
$access = Await ($listener.RequestAccessAsync()) ([Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus])
$allowed = ($access -eq 'Allowed')
$listType = [System.Collections.Generic.IReadOnlyList[Windows.UI.Notifications.UserNotification]]
$seen = @{}
$primed = $false
$recorders = 'obs64','obs32','obs','ScreenToGif','Bandicam','CamtasiaRecorder','Loom'
$builders = 'msbuild','cargo','rustc','ninja','cmake','gradle','dotnet'
[Console]::Out.WriteLine('ready'); [Console]::Out.Flush()
while ($true) {
  $o = [ordered]@{}
  try { $o.brightness = [int](Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object -First 1).CurrentBrightness } catch { $o.brightness = $null }
  $rec = Get-Process -Name $recorders -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -or $_.ProcessName -eq 'ScreenToGif' } | Select-Object -First 1
  $o.recording = if ($rec) { $rec.ProcessName } else { $null }
  $build = Get-Process -Name $builders -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $build) {
    $node = Get-CimInstance Win32_Process -Filter "Name='node.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -match '\b(next|vite|webpack|tsc|electron-builder)\b.*\bbuild\b|\bbuild\b.*\b(next|vite|webpack|tsc)\b|run build' } | Select-Object -First 1
    if ($node) { $o.build = 'node build' } else { $o.build = $null }
  } else { $o.build = $build.ProcessName }
  $fresh = @()
  if ($allowed) {
    try {
      $list = Await ($listener.GetNotificationsAsync([Windows.UI.Notifications.NotificationKinds]::Toast)) $listType
      foreach ($n in $list) {
        if ($seen.ContainsKey($n.Id)) { continue }
        $seen[$n.Id] = $true
        if (-not $primed) { continue }
        $texts = @($n.Notification.Visual.GetBinding('ToastGeneric').GetTextElements() | ForEach-Object { $_.Text })
        $fresh += [ordered]@{ app = $n.AppInfo.DisplayInfo.DisplayName; title = $texts[0]; body = (($texts | Select-Object -Skip 1) -join ' ') }
      }
    } catch { }
  }
  $primed = $true
  $o.notifications = $fresh
  $o.notificationAccess = $allowed
  [Console]::Out.WriteLine(($o | ConvertTo-Json -Compress -Depth 4)); [Console]::Out.Flush()
  Start-Sleep -Milliseconds 1500
}
`
