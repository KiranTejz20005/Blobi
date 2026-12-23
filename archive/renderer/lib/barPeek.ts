import type { NowPlaying } from '../hooks/useNowPlaying'
import type { Timer } from '../hooks/useTimer'
import type { AgentSession } from '../hooks/useAgents'
import type { Activity } from './liveActivity'

/** Closed-bar peek targets (scroll wheel on the pill). */
export type BarPeek = 'music' | 'focus' | 'recording' | 'build' | 'download' | 'agents'

/** A session that is running: working or waiting on you. Done and idle ones are not counted. */
export const agentRunning = (a: AgentSession) => a.state === 'working' || a.state === 'waiting'

/** Whether there is an agent worth the bar's attention. */
export const agentsActive = (agents: AgentSession[] = []) => agents.some(agentRunning)

/** Which peeks are available right now, stable priority order. */
export const barPeekOptions = (p: {
  nowPlaying: NowPlaying | null
  timer: Timer
  activity?: Activity
  agents?: AgentSession[]
}): BarPeek[] => {
  const out: BarPeek[] = []
  if (p.nowPlaying?.isPlaying) out.push('music')
  const timerActive = p.timer.isRunning || (!p.timer.isRunning && p.timer.remainingMs > 0 && !p.timer.finished)
  if (timerActive) out.push('focus')
  if (p.activity?.recording) out.push('recording')
  if (p.activity?.build) out.push('build')
  if (p.activity?.download) out.push('download')
  if (agentsActive(p.agents)) out.push('agents')
  return out
}
