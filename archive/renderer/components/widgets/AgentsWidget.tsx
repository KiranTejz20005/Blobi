import React from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { GitBranch } from 'lucide-react'
import { Tile } from '../ui/tile'
import { Title } from '../ui/widgetParts'
import { span } from '../../lib/widgets'
import { useAgents, type AgentSession } from '../../hooks/useAgents'

const DOT: Record<AgentSession['state'], string> = {
  idle: 'bg-white/35',
  working: 'bg-ios-blue',
  waiting: 'bg-ios-orange',
  done: 'bg-ios-green',
}
const STATE: Record<AgentSession['state'], string> = { idle: 'Idle', working: 'Working', waiting: 'Needs you', done: 'Done' }

const SOURCE: Record<AgentSession['source'], string> = { claude: 'Claude', cursor: 'Cursor', codex: 'Codex', antigravity: 'Antigravity' }

const spring ={ type: 'spring' as const, stiffness: 420, damping: 36 }

/**
 * Claude Code sessions: what each is doing, and a permission it is waiting on, which you can
 * allow or deny from here instead of switching to the terminal.
 */
export const AgentsWidget: React.FC = () => {
  const { sessions, connected, connect, decide } = useAgents()
  const waiting = sessions.filter((s) => s.pending).length

  return (
    <Tile width={span(4)}>
      <div className="flex h-full flex-col">
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-purple)">Agents</Title>
          {waiting > 0 ? (
            <span className="text-[11px] font-semibold leading-none text-ios-orange">{waiting} waiting</span>
          ) : sessions.length > 0 ? (
            <span className="text-[11px] leading-none text-white/50">{sessions.length} {sessions.length === 1 ? 'session' : 'sessions'}</span>
          ) : null}
        </div>

        {connected === false ? (
          <div className="my-auto flex flex-col items-center gap-2 text-center">
            <span className="text-[12px] leading-snug text-white/70">See Claude Code, Cursor, Codex and Antigravity sessions from here.</span>
            <button
              type="button"
              onClick={() => void connect()}
              className="rounded-full bg-white px-3 py-1 text-[12px] font-semibold text-black transition-transform active:scale-95"
            >
              Connect Claude Code
            </button>
          </div>
        ) : sessions.length === 0 ? (
          <div className="my-auto text-center text-[12px] leading-snug text-white/60">No sessions running.<br />Start a coding agent.</div>
        ) : (
          <div className="mt-2 flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto [scrollbar-width:none]">
            <AnimatePresence initial={false}>
              {sessions.map((s) => (
                <motion.div
                  key={s.id}
                  layout="position"
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0 }}
                  transition={spring}
                  className="shrink-0 rounded-[10px] bg-white/[0.07] px-2.5 py-1.5"
                >
                  <div className="flex items-center gap-1.5">
                    <span className="relative grid h-[8px] w-[8px] shrink-0 place-items-center">
                      {s.state === 'working' && <span className="absolute inset-0 animate-ping rounded-full bg-ios-blue/60" />}
                      <span className={`h-[8px] w-[8px] rounded-full ${DOT[s.state]}`} />
                    </span>
                    <span className="min-w-0 flex-1 truncate text-[12.5px] font-medium leading-none text-white">{s.title || s.name}</span>
                    <span className="shrink-0 text-[10.5px] leading-none text-white/50">{SOURCE[s.source]} · {s.title ? `${s.name} · ` : ''}{STATE[s.state]}</span>
                  </div>
                  {s.pending ? (
                    <div className="mt-1.5">
                      <div className="truncate text-[11px] leading-tight text-white/70">
                        <span className="font-semibold text-white/90">{s.pending.tool}</span> · {s.pending.summary}
                      </div>
                      <div className="mt-1.5 flex gap-1.5">
                        <button
                          type="button"
                          onClick={() => decide(s.pending!.id, false)}
                          className="h-[24px] flex-1 rounded-full bg-white/[0.12] text-[11.5px] font-semibold text-white transition-[transform,background-color] hover:bg-white/[0.2] active:scale-95"
                        >
                          Deny
                        </button>
                        <button
                          type="button"
                          onClick={() => decide(s.pending!.id, true)}
                          className="h-[24px] flex-1 rounded-full bg-white text-[11.5px] font-semibold text-black transition-transform active:scale-95"
                        >
                          Allow
                        </button>
                      </div>
                    </div>
                  ) : (
                    s.detail && <div className="mt-1 truncate text-[11px] leading-tight text-white/55">{s.detail}</div>
                  )}
                  {s.git && (
                    <div className="mt-1 flex items-center gap-1.5 text-[10.5px] leading-none text-white/45" title={s.git.files.join('\n')}>
                      <GitBranch size={11} strokeWidth={2.2} className="shrink-0" />
                      <span className="truncate">{s.git.branch}</span>
                      <span className="shrink-0">· {s.git.changed === 0 ? 'clean' : `${s.git.changed} changed`}</span>
                    </div>
                  )}
                </motion.div>
              ))}
            </AnimatePresence>
          </div>
        )}
      </div>
    </Tile>
  )
}
