/**
 * Claude Code tasks started from the notch. Each one is a real `claude -p` process in the
 * folder you picked, run with --output-format stream-json so its progress can be read as it
 * happens. A follow-up is another `claude -p --resume <session>` in the same folder, and Stop
 * ends the process. Nothing here is simulated: if `claude` is not installed, nothing starts.
 *
 * Non-interactive Claude Code cannot ask for permission, so a tool that needs it is refused
 * and Claude says so in its answer. Allow-from-the-notch is for the sessions you run in a
 * terminal (see agents.ts).
 */
import { BrowserWindow, dialog, ipcMain } from 'electron'
import { type ChildProcess, execFile, spawn } from 'node:child_process'
import { basename } from 'node:path'

interface Run {
  id: string
  cwd: string
  name: string
  state: 'running' | 'done' | 'failed' | 'stopped'
  /** Claude's own session id, once it has said it, so a follow-up can resume the conversation. */
  sessionId: string | null
  prompt: string
  /** What it is doing now. */
  activity: string
  /** Its answer, once it has one. */
  answer: string
  started: number
  costUsd: number | null
}

const runs = new Map<string, Run>()
const procs = new Map<string, ChildProcess>()
let counter = 0

const clip = (text: string, max: number) => {
  const flat = text.replace(/\s+/g, ' ').trim()
  return flat.length > max ? `${flat.slice(0, max - 1)}…` : flat
}

const snapshot = () => [...runs.values()].sort((a, b) => b.started - a.started)

const broadcast = () => {
  const list = snapshot()
  for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('runner:update', list)
}

/** Where `claude` is: on PATH, through `where`, which is what a Windows install gives. */
const findClaude = () =>
  new Promise<string | null>((resolve) =>
    execFile('where', ['claude'], { windowsHide: true, timeout: 4000 }, (error, stdout) => {
      const first = error ? '' : stdout.split(/\r?\n/).find((line) => /\.(exe|cmd)$/i.test(line.trim()))
      resolve(first ? first.trim() : null)
    }),
  )

const read = (run: Run, line: string) => {
  let event: any
  try {
    event = JSON.parse(line)
  } catch {
    return
  }
  if (event.session_id) run.sessionId = event.session_id
  if (event.type === 'assistant') {
    for (const part of event.message?.content ?? []) {
      if (part.type === 'tool_use') {
        const input = part.input ?? {}
        run.activity = `${part.name} · ${clip(String(input.command ?? input.file_path ?? input.path ?? input.pattern ?? ''), 80)}`
      } else if (part.type === 'text' && part.text) {
        run.activity = clip(part.text, 120)
      }
    }
  } else if (event.type === 'result') {
    run.answer = String(event.result ?? '')
    run.costUsd = typeof event.total_cost_usd === 'number' ? event.total_cost_usd : null
    run.state = event.is_error ? 'failed' : 'done'
  }
}

const launch = async (run: Run, prompt: string, resume: string | null) => {
  const exe = await findClaude()
  if (!exe) {
    run.state = 'failed'
    run.answer = 'Claude Code is not installed, or is not on your PATH.'
    broadcast()
    return
  }
  run.state = 'running'
  run.prompt = prompt
  run.activity = 'Starting…'
  run.answer = ''
  broadcast()
  const args = ['-p', prompt, '--output-format', 'stream-json', '--verbose', ...(resume ? ['--resume', resume] : [])]
  // A .cmd shim needs a shell; the real .exe does not.
  const child = spawn(exe, args, { cwd: run.cwd, windowsHide: true, shell: /\.cmd$/i.test(exe), stdio: ['ignore', 'pipe', 'pipe'] })
  procs.set(run.id, child)
  let buffer = ''
  let errors = ''
  child.stdout?.on('data', (chunk: Buffer) => {
    buffer += chunk.toString()
    const lines = buffer.split(/\r?\n/)
    buffer = lines.pop() ?? ''
    for (const line of lines) read(run, line)
    broadcast()
  })
  child.stderr?.on('data', (chunk: Buffer) => {
    errors = (errors + chunk.toString()).slice(-600)
  })
  child.on('error', (error) => {
    run.state = 'failed'
    run.answer = error.message
    broadcast()
  })
  child.on('exit', (code) => {
    procs.delete(run.id)
    if (buffer.trim()) read(run, buffer)
    if (run.state === 'running') {
      run.state = code === 0 ? 'done' : 'failed'
      if (code !== 0 && !run.answer) run.answer = clip(errors, 200) || `Exited with code ${code}`
    }
    broadcast()
  })
}

const kill = (id: string) => {
  const child = procs.get(id)
  if (!child?.pid) return
  // Claude starts its own helpers: end the whole tree.
  execFile('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true }, () => {})
}

export function registerRunnerIpc() {
  ipcMain.handle('runner:get', async () => ({ runs: snapshot(), installed: (await findClaude()) !== null }))
  ipcMain.handle('runner:pick', async () => {
    const { canceled, filePaths } = await dialog.showOpenDialog({ title: 'Choose a project folder', properties: ['openDirectory'] })
    return canceled ? null : filePaths[0]
  })
  ipcMain.handle('runner:start', async (_event, cwd: unknown, prompt: unknown) => {
    if (typeof cwd !== 'string' || typeof prompt !== 'string' || !prompt.trim()) return null
    const run: Run = { id: `run-${++counter}`, cwd, name: basename(cwd) || cwd, state: 'running', sessionId: null, prompt, activity: '', answer: '', started: Date.now(), costUsd: null }
    runs.set(run.id, run)
    void launch(run, prompt, null)
    return run.id
  })
  ipcMain.handle('runner:send', async (_event, id: unknown, prompt: unknown) => {
    const run = typeof id === 'string' ? runs.get(id) : undefined
    if (!run || typeof prompt !== 'string' || !prompt.trim() || run.state === 'running' || !run.sessionId) return false
    void launch(run, prompt, run.sessionId)
    return true
  })
  ipcMain.handle('runner:stop', (_event, id: unknown) => {
    const run = typeof id === 'string' ? runs.get(id) : undefined
    if (!run || run.state !== 'running') return
    run.state = 'stopped'
    run.activity = 'Stopped'
    kill(run.id)
    broadcast()
  })
  ipcMain.handle('runner:dismiss', (_event, id: unknown) => {
    if (typeof id !== 'string') return
    kill(id)
    runs.delete(id)
    broadcast()
  })
}

export const stopRunner = () => {
  for (const id of procs.keys()) kill(id)
}
