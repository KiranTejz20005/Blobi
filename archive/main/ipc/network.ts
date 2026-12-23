/**
 * Network throughput for the Network widget: bytes per second in and out, summed over every
 * adapter, from Windows' own performance counter. One PowerShell is kept alive while the widget
 * keeps asking, and stopped a few seconds after it stops.
 *
 * ponytail: the counter path is the English name, as with the GPU reading in usage.ts.
 */
import { ipcMain } from 'electron'
import { type ChildProcess, spawn } from 'child_process'

const SCRIPT = (parent: number) => `
while ($true) {
  if (-not (Get-Process -Id ${parent} -ErrorAction SilentlyContinue)) { exit }
  $r = Get-Counter '\\Network Interface(*)\\Bytes Received/sec','\\Network Interface(*)\\Bytes Sent/sec' -ErrorAction SilentlyContinue
  $in = 0; $out = 0
  foreach ($c in $r.CounterSamples) { if ($c.Path -match 'received') { $in += $c.CookedValue } else { $out += $c.CookedValue } }
  [Console]::Out.WriteLine("$([math]::Round($in)) $([math]::Round($out))"); [Console]::Out.Flush()
}`

const IDLE = 6000
let sampler: ChildProcess | null = null
let reading: { down: number; up: number } | null = null
let wantedUntil = 0
let reaper: ReturnType<typeof setInterval> | undefined

const stop = () => {
  sampler?.kill()
  sampler = null
  clearInterval(reaper)
  reaper = undefined
}

const start = () => {
  if (sampler) return
  sampler = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', SCRIPT(process.pid)], { windowsHide: true, stdio: ['ignore', 'pipe', 'ignore'] })
  let buffer = ''
  sampler.stdout?.on('data', (chunk: Buffer) => {
    buffer += chunk.toString()
    const lines = buffer.split(/\r?\n/)
    buffer = lines.pop() ?? ''
    for (const line of lines) {
      const [down, up] = line.split(' ').map(Number)
      if (Number.isFinite(down) && Number.isFinite(up)) reading = { down, up }
    }
  })
  sampler.on('exit', () => {
    sampler = null
  })
  reaper = setInterval(() => Date.now() > wantedUntil && stop(), 2000)
}

export function registerNetworkIpc() {
  ipcMain.handle('network:get', () => {
    wantedUntil = Date.now() + IDLE
    start()
    return reading
  })
}

export const stopNetworkIpc = stop
