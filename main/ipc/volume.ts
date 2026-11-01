/**
 * The default speakers' volume and mute, through Windows Core Audio (IAudioEndpointVolume).
 * One PowerShell holds the COM objects and answers one command per line, so a drag of the
 * slider is not a compile per step; it stops a minute after the last use.
 */
import { ipcMain } from 'electron'
import { type ChildProcess, spawn } from 'child_process'

const CS = `
using System; using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume { int f(); int g(); int h(); int i(); int SetMasterVolumeLevelScalar(float level, Guid ctx); int j(); int GetMasterVolumeLevelScalar(out float level); int k(); int l(); int m(); int n(); int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, Guid ctx); int GetMute(out bool mute); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice { int Activate(ref Guid id, int clsCtx, int p, out IAudioEndpointVolume v); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { int f(); int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice d); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Enumerator { }
public class Audio {
  static IAudioEndpointVolume Vol() { var e = new Enumerator() as IMMDeviceEnumerator; IMMDevice d; e.GetDefaultAudioEndpoint(0, 1, out d); var g = typeof(IAudioEndpointVolume).GUID; IAudioEndpointVolume v; d.Activate(ref g, 23, 0, out v); return v; }
  public static string State() { float f; bool m; var v = Vol(); v.GetMasterVolumeLevelScalar(out f); v.GetMute(out m); return f.ToString("0.###", System.Globalization.CultureInfo.InvariantCulture) + " " + (m ? "1" : "0"); }
  public static void Set(float f) { Vol().SetMasterVolumeLevelScalar(f, Guid.Empty); }
  public static void Mute(bool b) { Vol().SetMute(b, Guid.Empty); }
}`

const SCRIPT = `
Add-Type -TypeDefinition @'
${CS}
'@
[Console]::Out.WriteLine('ready'); [Console]::Out.Flush()
while (($line = [Console]::In.ReadLine()) -ne $null) {
  try {
    $p = $line.Split(' ')
    if ($p[0] -eq 'set') { [Audio]::Set([float]::Parse($p[1], [Globalization.CultureInfo]::InvariantCulture)) }
    elseif ($p[0] -eq 'mute') { [Audio]::Mute($p[1] -eq '1') }
    [Console]::Out.WriteLine([Audio]::State())
  } catch { [Console]::Out.WriteLine('error') }
  [Console]::Out.Flush()
}`

export interface Volume {
  level: number
  muted: boolean
}

let proc: ChildProcess | null = null
let ready: Promise<void> | null = null
let waiting: ((line: string) => void)[] = []
let idleTimer: ReturnType<typeof setTimeout> | undefined

const stop = () => {
  proc?.kill()
  proc = null
  ready = null
  waiting = []
}

const open = () => {
  if (ready) return ready
  const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(SCRIPT, 'utf16le').toString('base64')], { windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'] })
  proc = child
  let buffer = ''
  ready = new Promise<void>((resolve, reject) => {
    child.stdout?.on('data', (chunk: Buffer) => {
      buffer += chunk.toString()
      const lines = buffer.split(/\r?\n/)
      buffer = lines.pop() ?? ''
      for (const line of lines) {
        if (line === 'ready') resolve()
        else waiting.shift()?.(line)
      }
    })
    child.on('exit', () => {
      stop()
      reject(new Error('audio helper exited'))
    })
  })
  return ready
}

const ask = async (command: string): Promise<Volume | null> => {
  try {
    await open()
  } catch {
    return null
  }
  clearTimeout(idleTimer)
  idleTimer = setTimeout(stop, 60_000)
  const line = await new Promise<string>((resolve) => {
    waiting.push(resolve)
    proc?.stdin?.write(`${command}\n`)
    setTimeout(() => resolve('error'), 8000)
  })
  const [level, muted] = line.split(' ')
  const value = Number(level)
  return Number.isFinite(value) ? { level: value, muted: muted === '1' } : null
}

export function registerVolumeIpc() {
  ipcMain.handle('volume:get', () => ask('get'))
  ipcMain.handle('volume:set', (_event, level: unknown) => (typeof level === 'number' ? ask(`set ${Math.max(0, Math.min(1, level)).toFixed(3)}`) : null))
  ipcMain.handle('volume:mute', (_event, muted: unknown) => ask(`mute ${muted ? 1 : 0}`))
}

export const stopVolumeIpc = stop
