import React, { useCallback, useEffect, useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { ArrowUp, Download, FolderOpen, Plus, Square, Sun, X } from 'lucide-react'
import { Tile } from '../ui/tile'
import { Round, Title, stop } from '../ui/widgetParts'
import { span } from '../../lib/widgets'
import { Bar } from './ReferenceWidgets'

const spring = { type: 'spring' as const, stiffness: 420, damping: 36 }

const folderName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path

/** Mirrors Run in main/ipc/runner.ts. */
interface Run {
  id: string
  cwd: string
  name: string
  state: 'running' | 'done' | 'failed' | 'stopped'
  sessionId: string | null
  prompt: string
  activity: string
  answer: string
  costUsd: number | null
}

const STATE_DOT: Record<Run['state'], string> = { running: 'bg-ios-blue', done: 'bg-ios-green', failed: 'bg-ios-red', stopped: 'bg-white/35' }

const useRuns = () => {
  const [runs, setRuns] = useState<Run[]>([])
  const [installed, setInstalled] = useState<boolean | null>(null)
  useEffect(() => {
    let live = true
    window.bridge
      ?.invoke<{ runs: Run[]; installed: boolean }>('runner:get')
      .then((next) => {
        if (!live) return
        setRuns(next.runs)
        setInstalled(next.installed)
      })
      .catch(() => {})
    const off = window.bridge?.on<Run[]>('runner:update', (next) => live && setRuns(next))
    return () => {
      live = false
      off?.()
    }
  }, [])
  return { runs, installed }
}

const field = 'min-w-0 flex-1 bg-transparent text-[12.5px] text-white outline-none placeholder:text-white/45'

/** One task: what it is doing or answered, with Stop while it runs and a follow-up once it has finished. */
const RunRow: React.FC<{ run: Run }> = ({ run }) => {
  const [follow, setFollow] = useState('')
  const send = () => {
    if (!follow.trim()) return
    void window.bridge?.invoke('runner:send', run.id, follow)
    setFollow('')
  }
  const text = run.state === 'running' ? run.activity : run.answer || run.activity
  return (
    <motion.div layout="position" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={spring} className="shrink-0 rounded-[10px] bg-white/[0.07] px-2.5 py-1.5">
      <div className="flex items-center gap-1.5">
        <span className="relative grid h-[8px] w-[8px] shrink-0 place-items-center">
          {run.state === 'running' && <span className="absolute inset-0 animate-ping rounded-full bg-ios-blue/60" />}
          <span className={`h-[8px] w-[8px] rounded-full ${STATE_DOT[run.state]}`} />
        </span>
        <span className="min-w-0 flex-1 truncate text-[12.5px] font-medium leading-none text-white">{run.name}</span>
        {run.state === 'running' ? (
          <button type="button" aria-label={`Stop ${run.name}`} onClick={() => void window.bridge?.invoke('runner:stop', run.id)} className="grid h-[20px] w-[20px] place-items-center rounded-full bg-white/[0.14] text-white transition-transform active:scale-90">
            <Square size={9} strokeWidth={0} fill="currentColor" />
          </button>
        ) : (
          <button type="button" aria-label={`Dismiss ${run.name}`} onClick={() => void window.bridge?.invoke('runner:dismiss', run.id)} className="grid h-[20px] w-[20px] place-items-center rounded-full text-white/45 transition-colors hover:bg-white/10 hover:text-white">
            <X size={11} strokeWidth={2.4} />
          </button>
        )}
      </div>
      {text && <div className="mt-1 line-clamp-3 text-[11px] leading-snug text-white/65">{text}</div>}
      {run.state !== 'running' && run.sessionId && (
        <div className="mt-1.5 flex items-center gap-1.5 rounded-full bg-white/[0.08] py-[3px] pl-2.5 pr-[3px]" onClick={stop} data-no-drag>
          <input aria-label={`Follow up with ${run.name}`} value={follow} maxLength={2000} onChange={(event) => setFollow(event.target.value)} onKeyDown={(event) => event.key === 'Enter' && send()} placeholder="Follow up…" className={field} />
          <Round label="Send follow-up" size={20} tone="dark" disabled={!follow.trim()} onPress={send}>
            <ArrowUp size={11} strokeWidth={2.6} />
          </Round>
        </div>
      )}
    </motion.div>
  )
}

/** Claude Code tasks you start here: pick a folder, say what to do, watch it, stop it, follow up. */
export const ClaudeTasksWidget: React.FC = () => {
  const { runs, installed } = useRuns()
  const [composing, setComposing] = useState(false)
  const [cwd, setCwd] = useState<string | null>(null)
  const [prompt, setPrompt] = useState('')

  const pick = () =>
    window.bridge
      ?.invoke<string | null>('runner:pick')
      .then((path) => path && setCwd(path))
      .catch(() => {})
  const start = () => {
    if (!cwd || !prompt.trim()) return
    void window.bridge?.invoke('runner:start', cwd, prompt)
    setPrompt('')
    setComposing(false)
  }
  const form = composing || runs.length === 0

  return (
    <Tile width={span(4)}>
      <div className="flex h-full flex-col">
        <div className="flex items-center justify-between">
          <Title color="var(--color-ios-orange)">Claude tasks</Title>
          {runs.length > 0 && installed !== false && (
            <button type="button" aria-label={composing ? 'Cancel new task' : 'New task'} onClick={() => setComposing((c) => !c)} className="grid h-[20px] w-[20px] place-items-center rounded-full bg-white/[0.1] text-white transition-transform active:scale-90">
              {composing ? <X size={11} strokeWidth={2.6} /> : <Plus size={12} strokeWidth={2.6} />}
            </button>
          )}
        </div>
        {installed === false ? (
          <div className="my-auto text-center text-[12px] leading-snug text-white/60">Claude Code isn’t installed.</div>
        ) : (
          <div className="mt-2 flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto [scrollbar-width:none]" data-no-drag>
            <AnimatePresence initial={false}>
              {form && (
                <motion.div key="form" layout="position" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={spring} className="flex shrink-0 flex-col gap-1.5" onClick={stop}>
                  <button type="button" onClick={pick} className="flex h-[26px] items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 text-left text-[12px] text-white/80 transition-colors hover:bg-white/[0.14]">
                    <FolderOpen size={12} strokeWidth={2.2} className="shrink-0 text-white/55" />
                    <span className="min-w-0 truncate">{cwd ? folderName(cwd) : 'Choose a folder'}</span>
                  </button>
                  <div className="flex items-center gap-1.5 rounded-full bg-white/[0.08] py-[3px] pl-2.5 pr-[3px]">
                    <input aria-label="What should Claude do?" value={prompt} maxLength={4000} onChange={(event) => setPrompt(event.target.value)} onKeyDown={(event) => event.key === 'Enter' && start()} placeholder="What should Claude do?" className={field} />
                    <Round label="Start task" size={22} tone="dark" disabled={!cwd || !prompt.trim()} onPress={start}>
                      <ArrowUp size={12} strokeWidth={2.6} />
                    </Round>
                  </div>
                </motion.div>
              )}
              {runs.map((run) => (
                <RunRow key={run.id} run={run} />
              ))}
            </AnimatePresence>
          </div>
        )}
      </div>
    </Tile>
  )
}

/** Cursor: whether it is installed, the folders it opened lately, and a button to open another. */
export const CursorWidget: React.FC = () => {
  const [status, setStatus] = useState<{ installed: boolean; recent: string[] } | null>(null)
  useEffect(() => {
    void window.bridge
      ?.invoke<{ installed: boolean; recent: string[] }>('cursor:status')
      .then(setStatus)
      .catch(() => {})
  }, [])
  const open = (folder?: string) => void window.bridge?.invoke('cursor:open', folder)
  return (
    <Tile width={span(4)}>
      <div className="flex h-full flex-col">
        <div className="flex items-center justify-between">
          <Title color="var(--color-ios-teal)">Cursor</Title>
          {status?.installed && (
            <button type="button" onClick={() => open()} className="flex h-[22px] items-center gap-1 rounded-full bg-white/[0.1] px-2.5 text-[11px] font-medium text-white transition-transform active:scale-95">
              <FolderOpen size={11} strokeWidth={2.4} />
              Open folder
            </button>
          )}
        </div>
        {status === null ? null : !status.installed ? (
          <div className="my-auto text-center text-[12px] leading-snug text-white/60">Cursor isn’t installed.</div>
        ) : status.recent.length === 0 ? (
          <div className="my-auto text-center text-[12px] leading-snug text-white/60">No recent folders.</div>
        ) : (
          <div className="mt-2 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto [scrollbar-width:none]" data-no-drag>
            {status.recent.map((folder) => (
              <button key={folder} type="button" title={folder} onClick={() => open(folder)} className="flex shrink-0 items-center gap-2 rounded-[9px] bg-white/[0.07] px-2.5 py-[6px] text-left transition-colors hover:bg-white/[0.13]">
                <span className="min-w-0 flex-1 truncate text-[12.5px] leading-none text-white">{folderName(folder)}</span>
                <span className="shrink-0 text-[10.5px] text-white/45">Open</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </Tile>
  )
}

interface DownloadFile {
  name: string
  path: string
  size: number
  at: number
  active: boolean
}

const size = (bytes: number) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : bytes >= 1e6 ? `${Math.round(bytes / 1e6)} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`)

/** The newest files in Downloads; a browser's unfinished ones are marked. Click to show in the folder. */
export const DownloadsWidget: React.FC = () => {
  const [files, setFiles] = useState<DownloadFile[]>([])
  const refresh = useCallback(
    () =>
      window.bridge
        ?.invoke<DownloadFile[]>('downloads:get')
        .then(setFiles)
        .catch(() => {}),
    [],
  )
  useEffect(() => {
    void refresh()
    const timer = setInterval(refresh, 3000)
    return () => clearInterval(timer)
  }, [refresh])
  const active = files.filter((file) => file.active).length
  return (
    <Tile width={span(4)}>
      <div className="flex h-full flex-col">
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-green)">Downloads</Title>
          {active > 0 && <span className="text-[11px] font-semibold leading-none text-ios-blue">{active} downloading</span>}
        </div>
        {files.length === 0 ? (
          <div className="my-auto flex flex-col items-center gap-1.5 text-center">
            <Download size={20} strokeWidth={1.8} className="text-white/45" />
            <span className="text-[12px] text-white/60">No downloads yet.</span>
          </div>
        ) : (
          <div className="mt-2 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto [scrollbar-width:none]" data-no-drag>
            {files.map((file) => (
              <button key={file.path} type="button" title="Show in folder" onClick={() => void window.bridge?.invoke('downloads:reveal', file.path)} className="flex shrink-0 items-center gap-2 rounded-[9px] bg-white/[0.07] px-2.5 py-[6px] text-left transition-colors hover:bg-white/[0.13]">
                <span className="min-w-0 flex-1 truncate text-[12px] leading-none text-white">{file.name}</span>
                <span className={`shrink-0 text-[10.5px] ${file.active ? 'text-ios-blue' : 'text-white/45'}`}>{file.active ? 'Downloading' : size(file.size)}</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </Tile>
  )
}

/** The panel's brightness, where Windows exposes it (laptop screens). Written when you let go. */
export const BrightnessBar: React.FC = () => {
  const [level, setLevel] = useState<number | null | undefined>(undefined)
  const [drag, setDrag] = useState<number | null>(null)
  useEffect(() => {
    void window.bridge
      ?.invoke<number | null>('brightness:get')
      .then(setLevel)
      .catch(() => setLevel(null))
  }, [])
  const commit = () => {
    if (drag === null) return
    const value = drag
    void window.bridge?.invoke<number | null>('brightness:set', value).then((next) => next !== null && setLevel(next))
    setDrag(null)
  }
  const shown = drag ?? level ?? 0
  return (
    <Bar>
      <div className="flex h-full items-center gap-2.5 pl-1" onClick={stop}>
        <Sun size={16} strokeWidth={2} className="shrink-0 text-white/60" />
        {level === null ? (
          <span className="text-[12px] text-white/55">This screen can’t be dimmed from Windows.</span>
        ) : (
          <>
            <input type="range" min={0} max={100} step={1} disabled={level === undefined} aria-label="Brightness" value={Math.round(shown * 100)} data-no-drag onChange={(event) => setDrag(Number(event.target.value) / 100)} onPointerUp={commit} onKeyUp={commit} className="h-[6px] min-w-0 flex-1 cursor-pointer appearance-none rounded-full bg-white/20 accent-white disabled:opacity-40" />
            <span className="w-[34px] shrink-0 text-right text-[13px] font-semibold tabular-nums text-white/80">{level === undefined ? '–' : `${Math.round(shown * 100)}%`}</span>
          </>
        )}
      </div>
    </Bar>
  )
}
