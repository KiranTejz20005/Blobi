import { useEffect, useState } from 'react'

/** Mirrors Session in main/ipc/agents.ts. */
export interface AgentSession {
  id: string
  name: string
  /** Its first prompt: what the session is about. */
  title: string
  cwd: string
  state: 'idle' | 'working' | 'waiting' | 'done'
  detail: string
  updated: number
  pending: { id: string; tool: string; summary: string } | null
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
    decide: (requestId: string, allow: boolean) => void window.bridge?.invoke('agents:decide', requestId, allow),
  }
}
