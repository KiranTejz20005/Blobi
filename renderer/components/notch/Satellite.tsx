import React, { useEffect, useRef, useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { Check, Download, Hammer, Hourglass } from 'lucide-react'
import { ASKING, CLAUDE, ClaudeGlyph } from '../ui/ClaudeGlyph'
import { Ring } from '../ui/widgetParts'
import { companionColor } from '../ui/Companion'
import { body, pop } from '../../lib/motion'
import { lengthSeconds } from '../../lib/focus'
import { useNowSeconds } from '../../hooks/useNow'
import type { Avatar } from '../widgets/SettingsPanel'
import type { Timer } from '../../hooks/useTimer'
import type { AgentSession } from '../../hooks/useAgents'
import type { Activity, LiveKind } from './CollapsedStatus'

/** The circle is as tall as the closed notch. */
export const SATELLITE_SIZE = 30

const BLUE = '#0A84FF'
const RED = '#FF453A'
const GREEN = '#34C759'
/** How far the pointer may drift from the circle and its card before the card lets go. */
const LEAVE = 24

const clock = (ms: number) => {
  const total = Math.ceil(ms / 1000)
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`
}
const megabytes = (bytes: number) => `${Math.max(0.1, bytes / 1e6).toFixed(1)} MB`

/** A ring that turns while something is under way and its end is unknown. */
const Turning: React.FC<{ color: string; size?: number }> = ({ color, size = 22 }) => (
  <motion.svg viewBox="0 0 22 22" width={size} height={size} aria-hidden animate={{ rotate: 360 }} transition={{ duration: 1, repeat: Infinity, ease: 'linear' }}>
    <circle cx="11" cy="11" r="9" fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth={2.6} />
    <circle cx="11" cy="11" r="9" fill="none" stroke={color} strokeWidth={2.6} strokeLinecap="round" strokeDasharray="16 41" />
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
  /** Allow or deny an agent's pending request. */
  onDecide?: (requestId: string, allow: boolean) => void
  /** Bring the question back up in the notch. */
  onAsk?: () => void
  avatar?: Avatar | null
}

/** A small pill button in the card. */
const Action: React.FC<{ label: string; tone?: 'main' | 'quiet'; color?: string; onPress: () => void }> = ({ label, tone = 'quiet', color, onPress }) => (
  <motion.button
    type="button"
    whileTap={{ scale: 0.94 }}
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
export const SatelliteView: React.FC<SatelliteProps> = ({ kind, side, timer, minutes, activity, agents = [], onDecide, onAsk, avatar }) => {
  const [peek, setPeek] = useState(false)
  const circle = useRef<HTMLDivElement>(null)
  const card = useRef<HTMLDivElement>(null)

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
      } else if (!away) away = setTimeout(() => setPeek(false), 160)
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
            <motion.span initial={{ scale: 0 }} animate={{ scale: 1 }} transition={{ ...pop, delay: 0.25 }} className="grid place-items-center">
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
        <Hourglass size={10} strokeWidth={2.6} style={{ color: accent }} />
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
    label = `${activity?.build?.name ?? 'Build'}, building`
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
        <span className="mt-1.5 block truncate text-[15px] font-semibold leading-tight text-white">{activity?.build?.name}</span>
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
    label = needs ? 'An agent needs you' : 'An agent is working'
    face = (
      <span className="relative grid h-[22px] w-[22px] place-items-center">
        {/* Asking, a ring leaves the burst on every beat: it wants an answer. */}
        {needs && (
          <motion.span
            className="absolute inset-0 rounded-full"
            style={{ boxShadow: `inset 0 0 0 1.5px ${ASKING}` }}
            initial={{ scale: 0.8, opacity: 0.7 }}
            animate={{ scale: 1.7, opacity: 0 }}
            transition={{ duration: 1.5, repeat: Infinity, ease: 'easeOut' }}
          />
        )}
        <ClaudeGlyph size={20} state={needs ? 'asking' : 'working'} />
      </span>
    )
    const request = lead?.pending
    details = (
      <>
        <span className="text-[11px] font-semibold leading-none" style={{ color }}>
          {needs ? (waiting.length > 1 ? `${waiting.length} need you` : request?.questions ? 'Has a question' : 'Needs you') : agents.length > 1 ? `${agents.length} sessions working` : 'Working'}
        </span>
        <span className="mt-1.5 block truncate text-[14px] font-semibold leading-tight text-white">{lead?.title || lead?.name}</span>
        {request ? (
          <>
            <span className="mt-1 line-clamp-2 break-words text-[11.5px] leading-snug text-white/60">
              {request.questions ? request.summary : `${request.tool}${request.summary ? ` · ${request.summary}` : ''}`}
            </span>
            <div className="mt-3 flex gap-1.5">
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
          lead?.detail && <span className="mt-1 line-clamp-2 break-words text-[11.5px] leading-snug text-white/55">{lead.detail}</span>
        )}
      </>
    )
  }

  // The circle leaves the notch and returns into it along the same path.
  const gap = SATELLITE_SIZE + 12
  const hidden = { opacity: 0, scale: 0.3, x: side === 'right' ? -gap : gap }

  return (
    <div className="relative">
      <motion.div
        ref={circle}
        role="status"
        aria-label={label}
        initial={hidden}
        animate={{ opacity: 1, scale: 1, x: 0 }}
        exit={{ ...hidden, transition: { duration: 0.18 } }}
        transition={pop}
        onMouseEnter={() => setPeek(true)}
        className="pointer-events-auto grid cursor-default place-items-center rounded-full border border-white/[0.07] bg-[#0b0b0d]"
        style={{ width: SATELLITE_SIZE, height: SATELLITE_SIZE }}
      >
        {/* Swaps in place when what is running changes, rather than the circle being replaced. */}
        <motion.span key={`${kind}:${finished}`} className="grid place-items-center" initial={{ opacity: 0, scale: 0.6 }} animate={{ opacity: 1, scale: 1 }} transition={pop}>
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
            initial={{ opacity: 0, scale: 0.85, y: -6 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.92, transition: { duration: 0.12 } }}
            transition={pop}
            style={{ transformOrigin: side === 'right' ? 'top left' : 'top right' }}
            className={`squircle pointer-events-auto absolute top-full z-30 mt-2 w-[224px] rounded-[20px] border border-white/[0.08] bg-[#0b0b0d] p-3.5 shadow-[0_18px_40px_rgba(0,0,0,0.55)] ${side === 'right' ? 'left-0' : 'right-0'}`}
          >
            {details}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
