import { useEffect, useState } from 'react'

/** A question Claude asks, with the answers it offers. Mirrors Question in main/ipc/agents.ts. */
export interface AgentQuestion {
  question: string
  header: string
  options: { label: string; description: string }[]
  multiSelect: boolean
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
  }
}
