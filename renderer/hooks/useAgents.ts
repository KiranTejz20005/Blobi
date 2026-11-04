import { useEffect, useRef, useState } from 'react'
import type { FileDiff } from '../../shared/types/diff'

/** A question Claude asks, with the answers it offers. Mirrors Question in main/ipc/agents.ts. */
export interface AgentQuestion {
  question: string
  header: string
  options: { label: string; description: string }[]
  multiSelect: boolean
}

/** A message or transcript line in an agent chat. */
export interface AgentMessage {
  id: string
  role: 'user' | 'assistant' | 'tool'
  text: string
  timestamp: number
}

/** Mirrors Session in main/ipc/agents.ts. */
export interface AgentSession {
  id: string
  /** Which coding tool the session belongs to. */
  source: 'claude' | 'cursor' | 'codex' | 'antigravity'
  name: string
  /** Its first prompt: what the session is about. */
  title: string
  cwd: string
  state: 'idle' | 'working' | 'waiting' | 'done'
  detail: string
  updated: number
  pending: { id: string; tool: string; summary: string; questions?: AgentQuestion[] } | null
  git: { branch: string; changed: number; files: string[] } | null
  diffs?: FileDiff[]
  latestDiff?: FileDiff | null
}

/** How long the finish moment lasts: the circle's "done" beat before it lets go. */
export const FINISH_MS = 3200

/** The session that just finished (working or waiting, then done), for a few seconds; else null. */
export function useFinishedAgent(sessions: AgentSession[]) {
  const [finished, setFinished] = useState<AgentSession | null>(null)
  const before = useRef(new Map<string, AgentSession['state']>())

  useEffect(() => {
    let just: AgentSession | null = null
    for (const s of sessions) {
      const was = before.current.get(s.id)
      if (s.state === 'done' && (was === 'working' || was === 'waiting')) just = s
      before.current.set(s.id, s.state)
    }
    if (!just) return
    setFinished(just)
    const timer = setTimeout(() => setFinished(null), FINISH_MS)
    return () => clearTimeout(timer)
  }, [sessions])

  return finished
}

/** Claude Code sessions as they run, pushed from main as hook events arrive. */
export function useAgents() {
  const [sessions, setSessions] = useState<AgentSession[]>([])
  const [connected, setConnected] = useState<boolean | null>(null)

  useEffect(() => {
    let live = true
    window.bridge
      ?.invoke<{ sessions: AgentSession[]; connected: boolean }>('agents:get')
      .then((next) => {
        if (!live) return
        setSessions(next.sessions)
        setConnected(next.connected)
      })
      .catch(() => {})
    const off = window.bridge?.on<AgentSession[]>('agents:update', (next) => live && setSessions(next))
    return () => {
      live = false
      off?.()
    }
  }, [])

  return {
    sessions,
    connected,
    connect: () => window.bridge?.invoke<boolean>('agents:connect').then(setConnected),
    /** Allow or deny a request; for a question, answers maps each question to the option chosen. */
    decide: (requestId: string, allow: boolean, answers?: Record<string, string>) => void window.bridge?.invoke('agents:decide', requestId, allow, answers),
    /** Fetch the chronological chat transcript for this session. */
    getTranscript: (sessionId: string) => window.bridge?.invoke<AgentMessage[]>('agents:transcript', sessionId) ?? Promise.resolve([]),
    /** Fetch real-time code file diffs for this session. */
    getDiffs: (sessionId: string) => window.bridge?.invoke<FileDiff[]>('agents:get-diffs', sessionId) ?? Promise.resolve([]),
    /** Open modified file directly in VS Code or default system editor. */
    openFile: (filePath: string, line?: number) => window.bridge?.invoke<boolean>('agents:open-diff-file', filePath, line) ?? Promise.resolve(false),
  }
}
