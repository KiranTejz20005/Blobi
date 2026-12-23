/**
 * A persistent PowerShell script that polls screen recording, IDE builds, downloads,
 * screen brightness and Windows toast notifications in a single process.
 * Emits newline-delimited JSON every 1.5 seconds.
 */
export const ACTIVITY_SCRIPT = `
$ProgressPreference = 'SilentlyContinue'
$ErrorActionPreference = 'SilentlyContinue'
$recorders = @('ScreenToGif', 'obs64', 'obs32', 'ShareX', 'CamtasiaStudio', 'CamRecorder', 'Bandicam', 'Action', 'Captura', 'FlashBack', 'GeForceExperience', 'RadeonSoftware')
$builders = @('msbuild', 'devenv', 'cargo', 'rustc', 'cmake', 'ninja', 'gradlew', 'gradle', 'javac')

Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -like 'IAsyncOperation*' })[0]
function Await($WinRtTask, $ResultType) {
  $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
  $netTask = $asTask.Invoke($null, @($WinRtTask))
  $netTask.Wait(-1) | Out-Null
  $netTask.Result
}

$seen = @{}
$primed = $false
$listener = $null
$allowed = $false
try {
  $listener = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
  $accessType = [Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus]
  $listType = [System.Collections.Generic.IReadOnlyList[Windows.UI.Notifications.UserNotification]]
  $status = Await ($listener.RequestAccessAsync()) $accessType
  $allowed = ($status -eq [Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus]::Allowed)
} catch {
  $allowed = $false
}

[Console]::Out.WriteLine('ready'); [Console]::Out.Flush()
while ($true) {
  $o = [ordered]@{}
  try { $o.brightness = [int](Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object -First 1).CurrentBrightness } catch { $o.brightness = $null }
  $rec = Get-Process -Name $recorders -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -or $_.ProcessName -eq 'ScreenToGif' } | Select-Object -First 1
  $o.recording = if ($rec) { $rec.ProcessName } else { $null }
  $build = Get-Process -Name $builders -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($build) {
    $pname = $build.ProcessName.ToLower()
    if ($pname -match 'cargo|rustc') { $o.build = 'Cargo Project' }
    elseif ($pname -match 'msbuild|dotnet') { $o.build = 'Solution Build' }
    elseif ($pname -match 'cmake|ninja') { $o.build = 'CMake Build' }
    elseif ($pname -match 'gradle') { $o.build = 'Gradle Build' }
    else { $o.build = $build.ProcessName }
  } else {
    $node = Get-CimInstance Win32_Process -Filter "Name='node.exe'" -ErrorAction SilentlyContinue | Where-Object {
      $cmd = $_.CommandLine
      if (-not $cmd) { return $false }
      if ($cmd -match '(?i)(\\bdev\\b|\\.next[\\\\/]dev|nextron|patch-nextron|kill-port|simulate-agent|turbopack|clean:port)') { return $false }
      return ($cmd -match '(?i)\\b(next\\s+build|vite\\s+build|webpack\\s+build|run\\s+build|tsc\\s+--build|electron-builder\\s+(build|--))\\b')
    } | Select-Object -First 1
    if ($node) {
      $cmd = $node.CommandLine
      if ($cmd -match '(?i)next\\s+build') { $o.build = 'Next.js App' }
      elseif ($cmd -match '(?i)vite\\s+build') { $o.build = 'Vite App' }
      elseif ($cmd -match '(?i)electron-builder') { $o.build = 'Desktop Package' }
      else { $o.build = 'Project Build' }
    } else {
      $o.build = $null
    }
  }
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
