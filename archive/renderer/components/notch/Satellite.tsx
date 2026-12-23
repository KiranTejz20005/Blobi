import React, { useEffect, useRef, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Check, Download, Hammer, Hourglass, MessageSquare, Pause } from 'lucide-react'
import { ASKING, CLAUDE, ClaudeGlyph } from '../ui/ClaudeGlyph'
import { Ring } from '../ui/widgetParts'
import { companionColor } from '../ui/Companion'
import { body, pop } from '../../lib/motion'
import { lengthSeconds } from '../../lib/focus'
import { useNowSeconds } from '../../hooks/useNow'
import type { Avatar } from '../widgets/SettingsPanel'
import type { Timer } from '../../hooks/useTimer'
import type { AgentSession } from '../../hooks/useAgents'
import { agentRunning, formatBuildName, type Activity, type LiveKind } from './CollapsedStatus'

/** The circle is as tall as the closed notch. */
export const SATELLITE_SIZE = 30

const BLUE = '#0A84FF'
const RED = '#FF453A'
const GREEN = '#34C759'
/** Each coding tool has its own colour: Claude orange, Antigravity blue, Codex green, Cursor violet. */
const SOURCE_COLOR: Record<AgentSession['source'], string> = { claude: CLAUDE, antigravity: '#4C9AFF', codex: '#30D5A0', cursor: '#BF5AF2' }
const SOURCE_NAME: Record<AgentSession['source'], string> = { claude: 'Claude', antigravity: 'Antigravity', codex: 'Codex', cursor: 'Cursor' }
const STATE_NAME: Record<AgentSession['state'], string> = { idle: 'Idle', working: 'Working', waiting: 'Needs you', done: 'Done' }
/** How far the pointer may drift from the circle and its card before the card lets go. */
const LEAVE = 40

const clock = (ms: number) => {
  const total = Math.ceil(ms / 1000)
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`
}
const megabytes = (bytes: number) => `${Math.max(0.1, bytes / 1e6).toFixed(1)} MB`

/** A ring that turns while something is under way and its end is unknown. */
const Turning: React.FC<{ color: string; size?: number }> = ({ color, size = 22 }) => (
  <motion.svg viewBox="0 0 22 22" width={size} height={size} aria-hidden animate={{ rotate: 360 }} transition={{ duration: 1, repeat: Infinity, ease: 'linear' }}>
    <circle cx="11" cy="11" r="9" fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth={2.6} />
    <circle cx="11" cy="11" r="9" fill="none" stroke={color} strokeWidth={2.6} strokeLinecap="round" strokeDasharray="16 40.55" />
  </motion.svg>
)

/** How long something has been going, ticking on its own. */
const Elapsed: React.FC<{ since: number }> = ({ since }) => {
  const total = Math.max(0, Math.floor((useNowSeconds().getTime() - since) / 1000))
  return <>{`${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`}</>
}

interface SatelliteProps {
  kind: LiveKind
  /** Which side of the notch the circle sits on: the card opens away from the notch. */
  side: 'left' | 'right'
  timer: Timer
  /** The session length, for Again. */
  minutes: number
  activity?: Activity
  agents?: AgentSession[]
  /** The session that just finished, for its moment. */
  justFinished?: AgentSession | null
  finished?: AgentSession | null
  /** Allow or deny an agent's pending request. */
  onDecide?: (requestId: string, allow: boolean) => void
  /** Bring the question back up in the notch. */
  onAsk?: () => void
  onOpenChat?: (session: AgentSession) => void
  onOpenDiff?: (session: AgentSession) => void
  avatar?: Avatar | null
}

/** A small pill button in the card. */
const Action: React.FC<{ label: string; tone?: 'main' | 'quiet'; color?: string; onPress: () => void }> = ({ label, tone = 'quiet', color, onPress }) => (
  <motion.button
    type="button"
    whileTap={{ scale: 0.96 }}
    transition={body}
    onClick={(event) => {
      event.stopPropagation()
      onPress()
    }}
    className="h-[24px] rounded-full px-3.5 text-[11.5px] font-semibold leading-none transition-colors"
    style={tone === 'main' ? { background: color ?? 'white', color: 'black' } : { background: 'rgba(255,255,255,0.1)', color: 'white' }}
  >
    {label}
  </motion.button>
)

/**
 * The second thing running, in a circle of its own beside the notch, as the Island splits
 * in two. Hover it and a small card opens under it with only what belongs to it: the timer's
 * time and its controls, a recording's length, an agent's request and Allow or Deny. The
 * whole notch stays shut; it is the circle's card, not the notch's.
 */
export const SatelliteView: React.FC<SatelliteProps> = ({ kind, side, timer, minutes, activity, agents: all = [], justFinished: justFinishedProp = null, finished: finishedProp = null, onDecide, onAsk, onOpenChat, onOpenDiff, avatar }) => {
  const justFinished = finishedProp ?? justFinishedProp
  // Only the sessions that are running, as many as there are.
  const agents = all.filter(agentRunning)
  const calm = useReducedMotion()
  const [peek, setPeek] = useState(false)
  const circle = useRef<HTMLDivElement>(null)
  const card = useRef<HTMLDivElement>(null)

  useEffect(() => {
    // Notify chassis immediately so the main-process hit test includes the popup card bounds
    window.dispatchEvent(new CustomEvent('notch:report-bounds'))
  }, [peek])

  // The card lets go when the pointer has really left the circle and the card. DOM leave
  // events cannot be trusted here: the window stops taking the mouse past their edge.
  useEffect(() => {
    if (!peek) return
    let away: ReturnType<typeof setTimeout> | undefined
    const off = window.bridge?.on<{ x: number; y: number }>('notch:cursor', ({ x, y }) => {
      const near = [circle.current, card.current].some((el) => {
        if (!el) return false
        const r = el.getBoundingClientRect()
        return Math.hypot(Math.max(r.left - x, 0, x - r.right), Math.max(r.top - y, 0, y - r.bottom)) <= LEAVE
      })
      if (near) {
        clearTimeout(away)
        away = undefined
      } else if (!away) away = setTimeout(() => setPeek(false), 500)
    })
    return () => {
      off?.()
      clearTimeout(away)
    }
  }, [peek])

  const accent = avatar && avatar !== 'photo' ? companionColor(avatar) : BLUE
  const paused = !timer.isRunning && timer.remainingMs > 0 && !timer.finished
  const finished = timer.finished && !timer.isRunning
  const waiting = agents.filter((a) => a.state === 'waiting')
  const lead = waiting[0] ?? agents.find((a) => a.state === 'working') ?? agents[0]

  let label = ''
  let face: React.ReactNode = null
  let details: React.ReactNode = null

  if (kind === 'focus' && finished) {
    label = "Focus done. Time's up"
    face = (
      <span className="relative grid h-[22px] w-[22px] place-items-center">
        {/* Time's up: a ripple that leaves the circle, three times, then rests. */}
        {[0, 1].map((i) => (
          <motion.span
            key={i}
            className="absolute inset-0 rounded-full"
            style={{ boxShadow: `inset 0 0 0 2px ${GREEN}` }}
            initial={{ scale: 1, opacity: 0.7 }}
            animate={{ scale: 2.1, opacity: 0 }}
            transition={{ duration: 1.1, delay: 0.15 + i * 0.4, repeat: 2, repeatDelay: 0.5, ease: 'easeOut' }}
          />
        ))}
        <motion.span initial={{ rotate: 0 }} animate={{ rotate: [0, -14, 12, -8, 5, 0] }} transition={{ duration: 0.7, delay: 0.1 }} className="grid place-items-center">
          <Ring size={24} stroke={3} share={1} color={GREEN}>
            <motion.span initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} transition={{ ...pop, delay: 0.25 }} className="grid place-items-center">
              <Check size={11} strokeWidth={3.4} style={{ color: GREEN }} />
            </motion.span>
          </Ring>
        </motion.span>
      </span>
    )
    details = (
      <>
        <span className="text-[11px] font-semibold leading-none" style={{ color: GREEN }}>Done</span>
        <span className="mt-1.5 block text-[18px] font-semibold leading-none tracking-[-0.02em] text-white">Time&apos;s up</span>
        <div className="mt-3 flex gap-1.5">
          <Action
            label="Again"
            tone="main"
            color={accent}
            onPress={() => {
              timer.reset()
              timer.start(lengthSeconds(minutes))
            }}
          />
          <Action label="Dismiss" onPress={() => timer.reset()} />
        </div>
      </>
    )
  } else if (kind === 'focus') {
    const share = timer.durationMs ? Math.max(0, Math.min(1, timer.remainingMs / timer.durationMs)) : 1
    const minutesLeft = Math.ceil(timer.remainingMs / 60000)
    label = `Focus, ${minutesLeft} ${minutesLeft === 1 ? 'minute' : 'minutes'} left`
    face = (
      <Ring size={24} stroke={3} share={share} color={accent}>
        {paused ? (
          <Pause size={9} strokeWidth={3} style={{ color: accent }} />
        ) : (
          <Hourglass size={10} strokeWidth={2.6} style={{ color: accent }} />
        )}
      </Ring>
    )
    details = (
      <>
        <span className="text-[11px] font-semibold leading-none text-white/55">{paused ? 'Paused' : 'Focusing'}</span>
        <span className="mt-1.5 block text-[26px] font-semibold leading-none tabular-nums tracking-[-0.035em]" style={{ color: accent }}>
          {clock(timer.remainingMs)}
        </span>
        <div className="mt-3 flex gap-1.5">
          <Action label={paused ? 'Resume' : 'Pause'} tone="main" color={paused ? accent : undefined} onPress={() => (paused ? timer.start(timer.remainingMs / 1000) : timer.stop())} />
          <Action label="Reset" onPress={() => timer.reset()} />
        </div>
      </>
    )
  } else if (kind === 'recording') {
    label = 'Screen recording'
    face = (
      <span className="relative grid h-[22px] w-[22px] place-items-center">
        <motion.span
          className="absolute inset-0 rounded-full"
          style={{ boxShadow: `inset 0 0 0 2.5px ${RED}` }}
          animate={{ scale: [1, 1.18, 1], opacity: [1, 0.45, 1] }}
          transition={{ duration: 1.4, repeat: Infinity, ease: 'easeInOut' }}
        />
        <span className="h-[9px] w-[9px] rounded-full" style={{ background: RED }} />
      </span>
    )
    details = (
      <>
        <span className="text-[11px] font-semibold leading-none" style={{ color: RED }}>Recording</span>
        <span className="mt-1.5 block text-[26px] font-semibold leading-none tabular-nums tracking-[-0.035em] text-white">
          {activity?.recording && <Elapsed since={activity.recording.since} />}
        </span>
        <span className="mt-2 block truncate text-[11.5px] leading-none text-white/55">{activity?.recording?.app}</span>
      </>
    )
  } else if (kind === 'build') {
    const buildName = formatBuildName(activity?.build?.name)
    label = `${buildName}, building`
    face = (
      <span className="relative grid h-[22px] w-[22px] place-items-center">
        <span className="absolute inset-0">
          <Turning color={BLUE} />
        </span>
        <Hammer size={9} strokeWidth={2.6} style={{ color: BLUE }} />
      </span>
    )
    details = (
      <>
        <span className="text-[11px] font-semibold leading-none" style={{ color: BLUE }}>Building</span>
        <span className="mt-1.5 block truncate text-[15px] font-semibold leading-tight text-white">{buildName}</span>
        <span className="mt-1 block text-[18px] font-semibold leading-none tabular-nums text-white/80">{activity?.build && <Elapsed since={activity.build.since} />}</span>
      </>
    )
  } else if (kind === 'download') {
    label = `Downloading ${activity?.download?.name ?? ''}`.trim()
    face = (
      <span className="relative grid h-[22px] w-[22px] place-items-center">
        <span className="absolute inset-0">
          <Turning color={BLUE} />
        </span>
        <Download size={9} strokeWidth={2.8} style={{ color: BLUE }} />
      </span>
    )
    details = (
      <>
        <span className="text-[11px] font-semibold leading-none" style={{ color: BLUE }}>Downloading</span>
        <span className="mt-1.5 block truncate text-[15px] font-semibold leading-tight text-white">{activity?.download?.name}</span>
        <span className="mt-1 block text-[18px] font-semibold leading-none tabular-nums text-white/80">{activity?.download ? megabytes(activity.download.bytes) : ''}</span>
      </>
    )
  } else {
    const needs = waiting.length > 0
    const color = needs ? ASKING : CLAUDE
    // The last running session just finished: its moment, in its own colour, before the circle lets go.
    const doneOnly = agents.length === 0 && !!justFinished
    const doneTint = SOURCE_COLOR[justFinished?.source ?? 'claude']
    label = doneOnly ? `${SOURCE_NAME[justFinished!.source]} finished` : needs ? 'An agent needs you' : 'An agent is working'
    face = doneOnly ? (
      <span className="relative grid h-[22px] w-[22px] place-items-center">
        {/* Two rings leave the circle once, then it rests. */}
        {!calm &&
          [0, 1].map((i) => (
            <motion.span
              key={i}
              className="absolute inset-0 rounded-full"
              style={{ boxShadow: `inset 0 0 0 1.5px ${doneTint}` }}
              initial={{ scale: 0.9, opacity: 0.8 }}
              animate={{ scale: 2.2, opacity: 0 }}
              transition={{ duration: 1, delay: 0.2 + i * 0.22, ease: 'easeOut' }}
            />
          ))}
        <Ring size={24} stroke={2.6} share={1} color={doneTint}>
          <motion.span initial={{ opacity: 0, scale: 0.9, rotate: -30 }} animate={{ opacity: 1, scale: 1, rotate: 0 }} transition={{ ...pop, delay: 0.08 }} className="grid place-items-center">
            <Check size={12} strokeWidth={3.4} style={{ color: doneTint }} />
          </motion.span>
        </Ring>
      </span>
    ) : (
      <span className="relative grid h-[22px] w-[22px] place-items-center">
        {/* Another session finished while some still run: one ring leaves the burst in its colour. */}
        {justFinished && !calm && (
          <motion.span
            key={justFinished.id}
            className="absolute inset-0 rounded-full"
            style={{ boxShadow: `inset 0 0 0 1.5px ${doneTint}` }}
            initial={{ scale: 0.9, opacity: 0.9 }}
            animate={{ scale: 2.1, opacity: 0 }}
            transition={{ duration: 0.9, ease: 'easeOut' }}
          />
        )}
        {/* Asking, a ring leaves the burst on every beat: it wants an answer. */}
        {needs && (
          <motion.span
            className="absolute inset-0 rounded-full"
            style={{ boxShadow: `inset 0 0 0 1.5px ${ASKING}` }}
            initial={{ scale: 0.8, opacity: 0.7 }}
            animate={calm ? { scale: 1.15, opacity: 0.35 } : { scale: 1.7, opacity: 0 }}
            transition={calm ? { duration: 0 } : { duration: 1.5, repeat: Infinity, ease: 'easeOut' }}
          />
        )}
        <ClaudeGlyph size={22} state={needs ? 'asking' : 'working'} color={needs ? ASKING : SOURCE_COLOR[lead?.source ?? 'claude']} />
        {/* More than one running: a count springs in on the corner, in the lead's colour. */}
        <AnimatePresence>
          {agents.length > 1 && (
            <motion.span
              key="count"
              initial={{ scale: 0.9, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              exit={{ scale: 0.9, opacity: 0 }}
              transition={pop}
              className="absolute -bottom-1.5 -right-2 grid h-[13px] min-w-[13px] place-items-center rounded-full px-[3px] text-[8.5px] font-bold leading-none text-black"
              style={{ background: needs ? ASKING : SOURCE_COLOR[lead?.source ?? 'claude'] }}
            >
              {agents.length}
            </motion.span>
          )}
        </AnimatePresence>
      </span>
    )
    const working = agents.filter((a) => a.state === 'working').length
    if (doneOnly && justFinished) {
      details = (
        <>
          <span className="text-[11px] font-semibold leading-none" style={{ color: GREEN }}>Done</span>
          <span className="mt-1.5 block truncate text-[14px] font-semibold leading-tight text-white">{justFinished.title || justFinished.name}</span>
          <span className="mt-1 block truncate text-[11px] leading-tight text-white/50">
            <span className="font-semibold" style={{ color: doneTint }}>{SOURCE_NAME[justFinished.source]}</span>
            {justFinished.name && justFinished.title ? ` · ${justFinished.name}` : ''}
          </span>
        </>
      )
    } else
    details = (
      <>
        <span className="text-[11px] font-semibold leading-none" style={{ color }}>
          {needs ? (waiting.length > 1 ? `${waiting.length} need you` : 'Needs you') : agents.length > 1 ? `${agents.length} sessions · ${working} working` : 'Working'}
        </span>
        <div className="mt-2 flex max-h-[260px] flex-col gap-2 overflow-y-auto [scrollbar-width:none]">
          <AnimatePresence initial mode="popLayout">
          {agents.map((a, i) => {
            const tint = SOURCE_COLOR[a.source]
            const request = a.pending
            return (
              <motion.div
                key={a.id}
                layout="position"
                initial={calm ? { opacity: 0 } : { opacity: 0, y: -8, scale: 0.94, filter: 'blur(4px)' }}
                animate={{ opacity: 1, y: 0, scale: 1, filter: 'blur(0px)' }}
                exit={calm ? { opacity: 0 } : { opacity: 0, scale: 0.94, filter: 'blur(4px)', transition: { duration: 0.16 } }}
                transition={{ type: 'spring', bounce: 0, duration: 0.4, delay: Math.min(i, 5) * 0.045 }}
                onClick={() => {
                  setPeek(false)
                  onOpenChat?.(a)
                }}
                className="group/agent shrink-0 rounded-[6px] p-2.5 transition-[background-color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08] cursor-pointer"
                style={{ background: `color-mix(in srgb, ${tint} 12%, rgba(255,255,255,0.045))`, boxShadow: `inset 0 1px 0 rgba(255,255,255,0.07), 0 0 0 0.5px color-mix(in srgb, ${tint} 28%, transparent)` }}
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="grid h-[20px] w-[20px] shrink-0 place-items-center rounded-full" style={{ background: `${tint}25` }}>
                      {a.state === 'working' || a.state === 'waiting' ? (
                        <ClaudeGlyph size={15} state={a.state === 'waiting' ? 'asking' : 'working'} color={a.state === 'waiting' ? ASKING : tint} />
                      ) : (
                        <Check size={13} strokeWidth={3} style={{ color: GREEN }} />
                      )}
                    </span>
                    <div className="min-w-0">
                      <span className="block truncate text-[12.5px] font-semibold leading-tight text-white group-hover/agent:text-white transition-colors">{a.title || a.name}</span>
                      <span className="mt-0.5 block truncate text-[10.5px] leading-tight text-white/55">
                        <span className="font-semibold" style={{ color: tint }}>{SOURCE_NAME[a.source]}</span> · {STATE_NAME[a.state]}
                        {a.name && a.title ? ` · ${a.name}` : ''}
                      </span>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    {(a.latestDiff || (a.diffs && a.diffs.length > 0)) && (
                      <motion.button
                        type="button"
                        whileTap={{ scale: 0.96 }}
                        onClick={(e) => {
                          e.stopPropagation()
                          setPeek(false)
                          onOpenDiff?.(a)
                        }}
                        className="flex items-center gap-1 rounded-full bg-emerald-500/15 [@media(hover:hover)]:hover:bg-emerald-500/25 px-2.5 py-1 text-[11px] font-semibold text-emerald-300 transition-[background-color,color,transform] duration-150 ease-out border border-emerald-500/20 shadow-xs"
                        title="View live code diff"
                      >
                        <span className="font-mono text-[10px]">±</span>
                        <span>Diff</span>
                      </motion.button>
                    )}

                    {onOpenChat && (
                      <motion.button
                        type="button"
                        whileTap={{ scale: 0.96 }}
                        onClick={(e) => {
                          e.stopPropagation()
                          setPeek(false)
                          onOpenChat(a)
                        }}
                        className="flex items-center gap-1 rounded-full bg-white/[0.1] [@media(hover:hover)]:hover:bg-white/[0.22] px-2.5 py-1 text-[11px] font-semibold text-white/90 [@media(hover:hover)]:hover:text-white transition-[background-color,color,transform] duration-150 ease-out shadow-xs"
                      >
                        <MessageSquare size={11} className="text-white/70" />
                        <span>Chat</span>
                      </motion.button>
                    )}
                  </div>
                </div>

                {a.latestDiff && (
                  <div
                    onClick={(e) => {
                      e.stopPropagation()
                      setPeek(false)
                      onOpenDiff?.(a)
                    }}
                    className="mt-1.5 flex items-center justify-between gap-1.5 text-[10.5px] font-mono px-2 py-1 rounded-lg bg-black/40 border border-white/[0.08] hover:border-emerald-500/30 transition-colors"
                  >
                    <span className="text-white/70 truncate">{a.latestDiff.fileName}</span>
                    <div className="flex items-center gap-1 shrink-0 font-semibold">
                      <span className="text-emerald-400">+{a.latestDiff.added}</span>
                      <span className="text-rose-400">−{a.latestDiff.removed}</span>
                    </div>
                  </div>
                )}
                {request ? (
                  <>
                    <span className="mt-2 line-clamp-2 break-words text-[11px] leading-snug text-white/70 bg-black/30 p-1.5 rounded-[8px] block">
                      {request.questions ? request.summary : `${request.tool}${request.summary ? ` · ${request.summary}` : ''}`}
                    </span>
                    <div className="mt-2 flex gap-1.5" onClick={(e) => e.stopPropagation()}>
                      {request.questions ? (
                        <Action label="Answer" tone="main" color={ASKING} onPress={() => onAsk?.()} />
                      ) : (
                        <>
                          <Action label="Allow" tone="main" color={GREEN} onPress={() => onDecide?.(request.id, true)} />
                          <Action label="Deny" onPress={() => onDecide?.(request.id, false)} />
                        </>
                      )}
                    </div>
                  </>
                ) : (
                  a.detail && <span className="mt-1.5 line-clamp-2 break-words text-[11px] leading-snug text-white/50">{a.detail}</span>
                )}
              </motion.div>
            )
          })}
          </AnimatePresence>
        </div>
      </>
    )
  }

  // The circle leaves the notch and returns into it along the same path.
  const gap = SATELLITE_SIZE + 12
  const hidden = { opacity: 0, scale: 0.88, x: side === 'right' ? -gap : gap }

  return (
    <div className="relative">
      <motion.div
        ref={circle}
        data-notch-part
        role="button"
        tabIndex={0}
        aria-label={label}
        initial={hidden}
        animate={{ opacity: 1, scale: 1, x: 0 }}
        exit={{ ...hidden, transition: { type: 'spring', stiffness: 450, damping: 28, opacity: { duration: 0.16 } } }}
        transition={{ type: 'spring', stiffness: 440, damping: 26 }}
        onMouseEnter={() => setPeek(true)}
        onClick={(event) => {
          event.stopPropagation()
          setPeek((prev) => !prev)
        }}
        whileTap={calm ? undefined : { scale: 0.96 }}
        className="pointer-events-auto grid cursor-pointer place-items-center rounded-full border border-transparent bg-black/95 backdrop-blur-2xl shadow-[0_6px_20px_rgba(0,0,0,0.75),0_0_0_1px_rgba(255,255,255,0.14),inset_0_1px_0_rgba(255,255,255,0.18)] transition-[background-color,box-shadow,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08] [@media(hover:hover)]:hover:shadow-[0_6px_20px_rgba(0,0,0,0.75),0_0_0_1px_rgba(255,255,255,0.3),inset_0_1px_0_rgba(255,255,255,0.18)]"
        style={{ width: SATELLITE_SIZE, height: SATELLITE_SIZE }}
      >
        {/* Swaps in place when what is running changes, rather than the circle being replaced. */}
        <motion.span
          key={`${kind}:${finished}`}
          className="grid place-items-center"
          initial={calm ? { opacity: 0 } : { opacity: 0, scale: 0.25, filter: 'blur(4px)' }}
          animate={{ opacity: 1, scale: 1, filter: 'blur(0px)' }}
          transition={calm ? { duration: 0.15 } : { type: 'spring', duration: 0.3, bounce: 0 }}
        >
          {face}
        </motion.span>
      </motion.div>

      <AnimatePresence>
        {peek && (
          <motion.div
            ref={card}
            // Counted as part of the notch for hovering and clicking, though the notch is shut.
            data-notch-part
            role="dialog"
            aria-label={label}
            // The card materializes out of the circle: scale and blur resolve together, from its corner.
            initial={calm ? { opacity: 0 } : { opacity: 0, y: 12, filter: 'blur(4px)' }}
            animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }}
            exit={calm ? { opacity: 0 } : { opacity: 0, y: -12, filter: 'blur(4px)', transition: { duration: 0.15, ease: [0.23, 1, 0.32, 1] } }}
            transition={calm ? { duration: 0.15 } : { type: 'spring', duration: 0.3, bounce: 0 }}
            style={{ transformOrigin: side === 'right' ? 'top left' : 'top right' }}
            className={`squircle pointer-events-auto absolute top-full z-30 mt-2.5 overscroll-contain ${kind === 'agents' ? 'w-[285px]' : 'w-[235px]'} rounded-[20px] border border-transparent bg-[#0c0c10]/95 backdrop-blur-3xl p-3.5 shadow-[0_24px_60px_rgba(0,0,0,0.85),0_0_0_1px_rgba(255,255,255,0.14),inset_0_1px_0_rgba(255,255,255,0.16)] ${side === 'right' ? 'left-0' : 'right-0'}`}
          >
            {details}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
