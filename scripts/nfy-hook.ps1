param(
  [Parameter(Position=0, Mandatory=$true)]
  [string]$Message
)

$pipeName = "notchforyou"
$pipe = New-Object System.IO.Pipes.NamedPipeClientStream(".", $pipeName, [System.IO.Pipes.PipeDirection]::InOut)

try {
  $pipe.Connect(1500)
  $writer = New-Object System.IO.StreamWriter($pipe)
  $reader = New-Object System.IO.StreamReader($pipe)

  $writer.WriteLine($Message)
  $writer.Flush()

  $response = $reader.ReadLine()
  if ($response) {
    Write-Output $response
  }
} catch {
  Write-Error "Could not connect to NotchForYou pipe \\.\pipe\$pipeName: $_"
} finally {
  if ($pipe.IsConnected) {
    $pipe.Close()
  }
}
