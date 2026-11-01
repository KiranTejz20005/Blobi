import React from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { BatteryLow, Bluetooth, Camera, Check, Download, Hourglass, Sun, Mic, Moon, Volume1, Volume2, VolumeX, Wifi, Zap } from 'lucide-react'
import { Ring as Gauge, Rolling } from '../ui/widgetParts'
import { fromEdge, glide, pop } from '../../lib/motion'
import { time12 } from '../../lib/time'
import type { NowPlaying } from '../../hooks/useNowPlaying'
import type { TaskStore } from '../../hooks/useTasks'
import type { Timer } from '../../hooks/useTimer'
import { companionColor } from '../ui/Companion'
import type { Avatar } from '../widgets/SettingsPanel'
import type { ProviderLimits } from '../../hooks/useAiLimits'
import type { PrivacyState } from '../../hooks/usePrivacy'
import type { BatteryState } from '../../hooks/useBattery'
import { useNow, useNowSeconds } from '../../hooks/useNow'
import { WARNING } from '../widgets/AiOrbs'
import { formatScreenTime } from '../../hooks/useScreenTime'
import type { AgentSession } from '../../hooks/useAgents'

const spring = { type: 'spring' as const, stiffness: 380, damping: 32 }

/** Three bars that only move while audio is playing. */
const Pulse: React.FC = () => (
  <div className="flex items-end gap-[2px] h-[9px]">
    {[0.85, 1.15, 0.95].map((duration, index) => (
      <motion.span
        key={index}
        className="w-[2px] rounded-full bg-white/70"
        animate={{ height: ['30%', '100%', '45%', '30%'] }}
        transition={{ duration, repeat: Infinity, ease: 'easeInOut', delay: index * 0.1 }}
      />
    ))}
  </div>
)

/**
 * Something that just happened, for the bar to show for a beat: a device
 * connecting, an app taking the microphone or camera, the battery changing, a
 * focus session starting. Each lays out the way the Island's compact view does:
 * something on the left, its status on the right.
 */
export type Moment = {
  kind: 'headphones' | 'wifi' | 'bluetooth' | 'mic' | 'camera' | 'battery' | 'charging' | 'focus' | 'focus-off' | 'volume' | 'brightness' | 'download-done' | 'notification' | 'full' | 'update'
  name: string
  /** A word for the right edge, where the kind has no gauge. */
  detail?: string
  /** The charge, 0–1, for a device or the PC: a ring or a battery. */
  level?: number | null
  /** For a notification: the sending app and the message's second line. */
  app?: string
  body?: string
}

/** How wide the closed notch grows to hold a moment. */
export const MOMENT_WIDTH = 320

/** Focus's own colour, as in Control Center. */
const FOCUS = '#C644FC'
const GOOD = '#34C759'
/** The earbuds and the plain glyphs: a soft white, not the full one. */
const INK = '#E9E9EC'

/** A pair of earbuds, which Lucide does not have: two heads on short stems. */
const Earbuds: React.FC<{ size?: number }> = ({ size = 20 }) => (
  <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor" aria-hidden>
    <circle cx="6.8" cy="7.2" r="3.9" />
    <rect x="4.9" y="9.6" width="3.8" height="10.4" rx="1.9" />
    <circle cx="17.2" cy="7.2" r="3.9" />
    <rect x="15.3" y="9.6" width="3.8" height="10.4" rx="1.9" />
  </svg>
)

/** The battery, drawn the way the status bar draws it: the fill grows from empty. */
const BatteryGlyph: React.FC<{ level: number; color: string; charging?: boolean }> = ({ level, color, charging }) => (
  <span className="relative block h-[13px] w-[27px] shrink-0" aria-hidden>
    <span className="absolute inset-y-0 left-0 right-[3px] rounded-[4px] border-[1.5px]" style={{ borderColor: `${color}66` }} />
    <span className="absolute right-0 top-1/2 h-[5px] w-[2px] -translate-y-1/2 rounded-r-[1px]" style={{ background: `${color}66` }} />
    <motion.span
      className="absolute bottom-[2.5px] left-[2.5px] top-[2.5px] origin-left rounded-[2px]"
      style={{ background: color, width: 18 }}
      initial={{ scaleX: 0 }}
      animate={{ scaleX: Math.max(0.1, Math.min(1, level)) }}
      transition={{ type: 'spring', stiffness: 120, damping: 20, delay: 0.15 }}
    />
    {charging && <Zap size={9} strokeWidth={0} fill="white" className="absolute left-[7px] top-[2px] text-white" />}
  </span>
)

/** Pops in from the edge it belongs to, a beat after the pill has opened. */
const Slot: React.FC<{ side: 'left' | 'right'; delay?: number; className?: string; children: React.ReactNode }> = ({ side, delay = 0.08, className = '', children }) => (
  <motion.span
    className={`flex min-w-0 items-center ${className}`}
    {...fromEdge(side)}
    transition={{ ...pop, delay }}
  >
    {children}
  </motion.span>
)

const Word: React.FC<{ color?: string; muted?: boolean; children: React.ReactNode }> = ({ color, muted, children }) => (
  <span className={`truncate text-[13px] font-semibold leading-none ${muted ? 'text-white/60' : 'text-white'}`} style={color ? { color } : undefined}>
    {children}
  </span>
)

/** A thin level bar that glides to its value: the volume pill's slider. Red when muted. */
const LevelBar: React.FC<{ level: number; color: string }> = ({ level, color }) => (
  <span className="relative block h-[4px] w-[64px] shrink-0 overflow-hidden rounded-full bg-white/[0.16]" aria-hidden>
    <motion.span
      className="absolute inset-y-0 left-0 w-full origin-left rounded-full"
      style={{ background: color }}
      initial={false}
      animate={{ scaleX: Math.max(0, Math.min(1, level)) }}
      transition={glide}
    />
  </span>
)

/** A tick that draws itself: the "done" of a full charge. */
const DrawnCheck: React.FC<{ color: string }> = ({ color }) => (
  <svg viewBox="0 0 16 16" width={16} height={16} aria-hidden>
    <motion.path
      d="M3 8.5l3.2 3.2L13 4.8"
      fill="none"
      stroke={color}
      strokeWidth={2.4}
      strokeLinecap="round"
      strokeLinejoin="round"
      initial={{ pathLength: 0 }}
      animate={{ pathLength: 1 }}
      transition={{ duration: 0.35, ease: 'easeOut', delay: 0.3 }}
    />
  </svg>
)

const percent = (level: number) => `${Math.round(level * 100)}%`
const levelColor = (level: number) => (level <= LOW_LEVEL ? LOW : GOOD)

/** What a moment puts on the left and the right of the pill. */
const layout = (moment: Moment): { left: React.ReactNode; right: React.ReactNode } => {
  const level = moment.level ?? null
  switch (moment.kind) {
    case 'headphones':
      return {
        left: <span style={{ color: INK }}><Earbuds /></span>,
        // The ring is the charge; with none to report, a tick says it connected.
        right:
          level != null ? (
            <Gauge size={20} stroke={3} share={level} color={levelColor(level)} />
          ) : (
            <span className="grid h-[20px] w-[20px] place-items-center rounded-full" style={{ background: GOOD }}>
              <Check size={12} strokeWidth={3.4} className="text-black" />
            </span>
          ),
      }
    case 'bluetooth':
      return {
        left: (
          <>
            <Bluetooth size={16} strokeWidth={2.2} className="mr-2 shrink-0 text-[#0A84FF]" />
            <Word>{moment.name}</Word>
          </>
        ),
        right: level != null ? <Gauge size={20} stroke={3} share={level} color={levelColor(level)} /> : <Word muted>{moment.detail ?? 'Connected'}</Word>,
      }
    case 'wifi':
      return {
        left: <Wifi size={18} strokeWidth={2.4} style={{ color: INK }} />,
        right: <Word muted>{moment.name}</Word>,
      }
    case 'mic':
    case 'camera': {
      const Icon = moment.kind === 'mic' ? Mic : Camera
      const color = moment.kind === 'mic' ? MIC : CAMERA
      return {
        left: <Icon size={17} strokeWidth={2.3} style={{ color }} />,
        right: <Word color={color}>{moment.name}</Word>,
      }
    }
    case 'focus':
      return {
        left: <Moon size={18} strokeWidth={2.2} fill={FOCUS} style={{ color: FOCUS }} />,
        right: <Word color={FOCUS}>{moment.detail ?? 'On'}</Word>,
      }
    case 'focus-off':
      return {
        left: <Moon size={18} strokeWidth={2.2} className="text-white/55" />,
        right: <Word muted>Off</Word>,
      }
    case 'volume': {
      const muted = moment.detail === 'muted'
      const value = level ?? 0
      const Icon = muted || value === 0 ? VolumeX : value < 0.5 ? Volume1 : Volume2
      const color = muted ? LOW : GOOD
      return {
        left: <Icon size={17} strokeWidth={2.3} style={{ color: muted ? LOW : INK }} />,
        right: (
          <span className="flex items-center gap-2.5">
            <LevelBar level={value} color={color} />
            <Rolling value={String(Math.round(value * 100))} className="min-w-[2ch] justify-end text-[12px] font-semibold text-white/80" />
          </span>
        ),
      }
    }
    case 'brightness':
      return {
        left: <Sun size={17} strokeWidth={2.3} style={{ color: INK }} />,
        right: (
          <span className="flex items-center gap-2.5">
            <LevelBar level={level ?? 0} color="#F5F5F7" />
            <Rolling value={String(Math.round((level ?? 0) * 100))} className="min-w-[2ch] justify-end text-[12px] font-semibold text-white/80" />
          </span>
        ),
      }
    case 'download-done':
      return {
        left: (
          <>
            <Download size={16} strokeWidth={2.4} className="mr-2 shrink-0 text-[#0A84FF]" />
            <Word>{moment.name}</Word>
          </>
        ),
        right: <DrawnCheck color={GOOD} />,
      }
    case 'notification':
      // Drawn by NotificationView, not this two-slot layout.
      return { left: null, right: null }
    case 'full':
      return {
        left: (
          <span className="flex items-baseline gap-1.5">
            <Word>Full Battery</Word>
            <Word color={GOOD}>100%</Word>
          </span>
        ),
        right: (
          <span className="flex items-center gap-2">
            <BatteryGlyph level={1} color={GOOD} />
            <DrawnCheck color={INK} />
          </span>
        ),
      }
    case 'update':
      return {
        left: (
          <>
            <Download size={16} strokeWidth={2.4} className="mr-2 shrink-0 text-[#0A84FF]" />
            <Word>{moment.name}</Word>
          </>
        ),
        right: <Word muted>{moment.detail ?? ''}</Word>,
      }
    case 'charging':
      return {
        left: <Word>{moment.name}</Word>,
        right: (
          <span className="flex items-center gap-2">
            {level != null && <Word color={GOOD}>{percent(level)}</Word>}
            <BatteryGlyph level={level ?? 1} color={GOOD} charging />
          </span>
        ),
      }
    case 'battery': {
      const low = level != null && level <= LOW_LEVEL
      const color = low ? LOW : INK
      return {
        left: <Word>{moment.name}</Word>,
        right: (
          <span className="flex items-center gap-2">
            {level != null && <Word color={color}>{percent(level)}</Word>}
            <BatteryGlyph level={level ?? 1} color={color} />
          </span>
        ),
      }
    }
  }
}

interface CollapsedStatusProps {
  nowPlaying: NowPlaying | null
  tasks: TaskStore
  timer: Timer
  /** The companion, for its colour (the focus ring); not drawn in the bar. */
  avatar?: Avatar | null
  photo?: string | null
  /** The right side: the time, the AI limits as rings, or today's screen time. */
  right: 'time' | 'ai' | 'screen'
  /** Today's screen time, for right = 'screen'. */
  screenMs?: number | null
  limits: ProviderLimits[]
  privacy: PrivacyState
  /** The laptop's charge: shown only while it is low and not charging. */
  battery?: BatteryState
  /** Something that just happened: the bar gives itself to it for a moment. */
  moment?: Moment | null
  /** Coding-agent sessions: while any is working or waiting, the bar shows them. */
  agents?: AgentSession[]
  /** A recording, build or download under way: shown while it lasts. */
  activity?: Activity
}

/** How wide the closed notch grows while it shows agents. */
export const AGENTS_WIDTH = 300

/** Whether there is an agent worth the bar's attention: one working or waiting on you. */
export const agentsActive = (agents: AgentSession[] = []) => agents.some((a) => a.state === 'working' || a.state === 'waiting')

/** The tool with a session window (Claude), else the first with any reading:
 *  its session and its longer window, for the two rings. */
const windows = (providers: ProviderLimits[]) => {
  const read = providers.flatMap((p) => ('limits' in p ? [p.limits] : []))
  const limits = read.find((l) => l.some((x) => x.label === 'SESSION')) ?? read[0]
  if (!limits) return null
  const session = limits.find((l) => l.label === 'SESSION')
  const long = limits.find((l) => l.label !== 'SESSION')
  return { session: session?.used ?? null, long: long?.used ?? null }
}

const colour = (used: number) => (used >= 80 ? WARNING : 'rgba(255,255,255,0.85)')

/** One ring of the pair: a faint track and the used part over it. */
const Ring: React.FC<{ r: number; used: number }> = ({ r, used }) => (
  <>
    <circle cx="8" cy="8" r={r} fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth="2" />
    <circle
      cx="8"
      cy="8"
      r={r}
      fill="none"
      stroke={colour(used)}
      strokeWidth="2"
      strokeLinecap="round"
      strokeDasharray={2 * Math.PI * r}
      strokeDashoffset={2 * Math.PI * r * (1 - Math.min(100, used) / 100)}
    />
  </>
)

/** The Island's privacy colours: orange for the microphone, green for the camera. */
export const MIC = '#FF9500'
export const CAMERA = '#34C759'
/** The phone's low-battery red. */
export const LOW = '#FF5F57'
/** At or under this, the bar keeps the charge in view. */
export const LOW_LEVEL = 0.2

/** The clock, 12-hour, with a small AM/PM. */
const Clock: React.FC = () => {
  const { clock, meridiem } = time12(useNow())
  return (
    <span className="flex items-baseline gap-[3px] whitespace-nowrap font-semibold tabular-nums text-white/75">
      <span className="text-[12px]">{clock}</span>
      <span className="text-[11px] text-white/55">{meridiem}</span>
    </span>
  )
}

/**
 * The right of the bar: the chosen reading (the time, unless the left already
 * shows it, or the AI rings), a low battery when there is one, then any
 * privacy dots at the very edge.
 */
const Right: React.FC<{
  right: 'time' | 'ai' | 'screen'
  screenMs?: number | null
  timeOnLeft: boolean
  limits: ProviderLimits[]
  privacy: PrivacyState
  battery?: BatteryState
}> = ({ right, screenMs, timeOnLeft, limits, privacy, battery }) => {
  const ai = right === 'ai' ? windows(limits) : null
  const dots = [privacy.camera && CAMERA, privacy.mic && MIC].filter(Boolean) as string[]
  const low = Boolean(battery?.supported && !battery.charging && battery.level <= LOW_LEVEL)

  return (
    <div className="ml-auto flex shrink-0 items-center gap-2">
      {right === 'time' ? (
        !timeOnLeft && <Clock />
      ) : right === 'screen' ? (
        screenMs != null && (
          <span aria-label="Screen time today" className="flex items-center gap-1 whitespace-nowrap text-[12px] font-semibold leading-none tabular-nums text-white/75">
            <Hourglass size={12} strokeWidth={2.2} className="block shrink-0 text-white/45" />
            <span className="block">{formatScreenTime(screenMs)}</span>
          </span>
        )
      ) : (
        ai && (
          // The Watch's rings: the weekly window outside, the session inside,
          // then both numbers in the same order as their labels, 5h / 7d.
          <span className="flex items-center gap-1.5">
            <svg viewBox="0 0 16 16" className="h-[13px] w-[13px] -rotate-90">
              {ai.long !== null && <Ring r={7} used={ai.long} />}
              {ai.session !== null && <Ring r={3.6} used={ai.session} />}
            </svg>
            <span className="text-[12px] font-semibold tabular-nums">
              {ai.session !== null && <span style={{ color: colour(ai.session) }}>{Math.round(ai.session)}%</span>}
              {ai.session !== null && ai.long !== null && <span className="text-white/50"> / </span>}
              {ai.long !== null && <span style={{ color: colour(ai.long) }}>{Math.round(ai.long)}%</span>}
            </span>
          </span>
        )
      )}
      <AnimatePresence>
        {low && battery && (
          <motion.span
            key="battery"
            aria-label="Battery low"
            initial={{ opacity: 0, width: 0 }}
            animate={{ opacity: 1, width: 'auto' }}
            exit={{ opacity: 0, width: 0 }}
            transition={spring}
            className="flex items-center gap-1 overflow-hidden whitespace-nowrap text-[11px] font-semibold tabular-nums"
            style={{ color: LOW }}
          >
            <BatteryLow size={12} strokeWidth={2.2} />
            {Math.round(battery.level * 100)}%
          </motion.span>
        )}
        {dots.map((color) => (
          <motion.span
            key={color}
            aria-label={
              color === MIC
                ? `Microphone in use${privacy.micApps.length ? `: ${privacy.micApps.join(', ')}` : ''}`
                : `Camera in use${privacy.cameraApps.length ? `: ${privacy.cameraApps.join(', ')}` : ''}`
            }
            initial={{ scale: 0, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            exit={{ scale: 0, opacity: 0 }}
            transition={{ type: 'spring', stiffness: 500, damping: 24 }}
            className="h-[6px] w-[6px] shrink-0 rounded-full"
            style={{ background: color }}
          />
        ))}
      </AnimatePresence>
    </div>
  )
}

const clock = (ms: number) => {
  const total = Math.ceil(ms / 1000)
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`
}

/**
 * What the notch says when it is closed.
 *
 * One thing at a time, most urgent first: a focus session running, then
 * music (just the art and a pulse — the title was a status line nobody read),
 * then what is left to do.
 */
const Status: React.FC<CollapsedStatusProps> = ({ nowPlaying, tasks, timer, avatar, right, screenMs, limits, privacy, battery }) => {
  const focusing = timer.isRunning
  const isPlaying = !focusing && Boolean(nowPlaying?.isPlaying)
  const idle = !focusing && !isPlaying

  return (
    <div className="flex min-w-0 flex-1 items-center gap-2.5">
      {/* Nothing running and nothing playing: the time takes the left. */}
      <AnimatePresence mode="popLayout">
        {idle && (
          <motion.div
            key="time"
            initial={{ opacity: 0, width: 0 }}
            animate={{ opacity: 1, width: 'auto' }}
            exit={{ opacity: 0, width: 0 }}
            transition={spring}
            className="overflow-hidden"
          >
            <Clock />
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence mode="popLayout">
        {focusing && (
          <motion.div
            key="focus"
            initial={{ opacity: 0, width: 0 }}
            animate={{ opacity: 1, width: 'auto' }}
            exit={{ opacity: 0, width: 0 }}
            transition={spring}
            className="flex items-center gap-1.5 overflow-hidden"
          >
            {/* The session as a ring, the same shape as the card it came from. */}
            <svg viewBox="0 0 12 12" className="h-[11px] w-[11px] shrink-0 -rotate-90">
              <circle cx="6" cy="6" r="4.5" fill="none" stroke="rgba(255,255,255,0.18)" strokeWidth="2" />
              <motion.circle
                cx="6"
                cy="6"
                r="4.5"
                fill="none"
                stroke={avatar && avatar !== 'photo' ? companionColor(avatar) : 'white'}
                strokeWidth="2"
                strokeLinecap="round"
                strokeDasharray={2 * Math.PI * 4.5}
                animate={{ strokeDashoffset: 2 * Math.PI * 4.5 * (timer.durationMs ? timer.remainingMs / timer.durationMs : 1) }}
                transition={{ ease: 'linear', duration: 0.3 }}
              />
            </svg>
            <span className="text-[12px] font-semibold tabular-nums text-white/80 whitespace-nowrap">
              {clock(timer.remainingMs)}
            </span>
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence mode="popLayout">
        {isPlaying && (
          <motion.div
            key="playing"
            initial={{ opacity: 0, width: 0 }}
            animate={{ opacity: 1, width: 'auto' }}
            exit={{ opacity: 0, width: 0 }}
            transition={spring}
            className="flex items-center gap-2 min-w-0 overflow-hidden"
          >
            {/* The art, then the title, then the pulse: what, which, and that it
                is still going — the Island's own order. */}
            {nowPlaying?.thumbnailUrl && (
              <img
                src={nowPlaying.thumbnailUrl}
                alt=""
                className="h-[16px] w-[16px] shrink-0 rounded-[4px] object-cover"
              />
            )}
            <Pulse />
          </motion.div>
        )}
      </AnimatePresence>

      <Right right={right} screenMs={screenMs} timeOnLeft={idle} limits={limits} privacy={privacy} battery={battery} />
    </div>
  )
}

/**
 * Something happening, the Island's way: the pill widens (the notch does that),
 * then the left side springs in from the left and the status from the right,
 * and after a beat both slide away and the usual bar returns. Announced to
 * screen readers as one sentence.
 */
const MomentView: React.FC<{ moment: Moment }> = ({ moment }) => {
  const { left, right } = layout(moment)
  const spoken = [moment.name, moment.level != null ? percent(moment.level) : moment.detail].filter(Boolean).join(', ')
  return (
    <motion.div
      role="status"
      aria-label={spoken}
      title={spoken}
      className="flex min-w-0 flex-1 items-center justify-between gap-3"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0, transition: { duration: 0.16 } }}
    >
      <Slot side="left" delay={0.05}>{left}</Slot>
      <Slot side="right" delay={0.14} className="shrink-0">{right}</Slot>
    </motion.div>
  )
}

/**
 * Agents, the Island's way: the session that needs you most on the left, with a pulse while
 * it works, and how many there are on the right. Orange and "Needs you" when one is waiting.
 */
const AgentsView: React.FC<{ agents: AgentSession[] }> = ({ agents }) => {
  const waiting = agents.filter((a) => a.state === 'waiting')
  const lead = waiting[0] ?? agents.find((a) => a.state === 'working') ?? agents[0]
  const colour = waiting.length ? WARNING : '#0A84FF'
  const right = waiting.length ? (waiting.length > 1 ? `${waiting.length} need you` : 'Needs you') : `${agents.length} ${agents.length === 1 ? 'session' : 'sessions'}`
  return (
    <motion.div
      role="status"
      aria-label={`${lead.title || lead.name}, ${right}`}
      className="flex min-w-0 flex-1 items-center justify-between gap-3"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0, transition: { duration: 0.12 } }}
    >
      <Slot side="left" delay={0.04} className="gap-2">
        <span className="relative grid h-[8px] w-[8px] shrink-0 place-items-center">
          <motion.span
            className="absolute inset-0 rounded-full"
            style={{ background: colour }}
            animate={{ scale: [1, 2.4], opacity: [0.55, 0] }}
            transition={{ duration: waiting.length ? 1 : 1.6, repeat: Infinity, ease: 'easeOut' }}
          />
          <span className="h-[8px] w-[8px] rounded-full" style={{ background: colour }} />
        </span>
        <Word>{lead.title || lead.name}</Word>
      </Slot>
      <Slot side="right" delay={0.1} className="shrink-0">
        <span className="whitespace-nowrap text-[12px] font-semibold leading-none" style={{ color: waiting.length ? WARNING : 'rgba(255,255,255,0.75)' }}>
          {right}
        </span>
      </Slot>
    </motion.div>
  )
}

/** Things that stay on the bar for as long as they last, unlike a moment. */
export interface Activity {
  /** A screen recorder is running: its name and when it was first seen. */
  recording: { app: string; since: number } | null
  build: { name: string; since: number } | null
  /** A download in progress: its name and the bytes so far. */
  download: { name: string; bytes: number } | null
}

export const NO_ACTIVITY: Activity = { recording: null, build: null, download: null }
export const activityActive = (a?: Activity) => Boolean(a && (a.recording || a.build || a.download))

/** The closed notch's size while it shows a notification: two lines, like the Island's banner. */
export const NOTIFICATION_WIDTH = 380
export const NOTIFICATION_HEIGHT = 64

const elapsed = (since: number, now: number) => {
  const total = Math.max(0, Math.floor((now - since) / 1000))
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`
}

const megabytes = (bytes: number) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(0.1, bytes / 1e6).toFixed(1)} MB`)

/** A ring that turns while something is under way and its end is unknown. */
const Spinner: React.FC<{ color: string }> = ({ color }) => (
  <motion.svg viewBox="0 0 20 20" width={18} height={18} aria-hidden animate={{ rotate: 360 }} transition={{ duration: 0.9, repeat: Infinity, ease: 'linear' }}>
    <circle cx="10" cy="10" r="7.5" fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth={2.4} />
    <circle cx="10" cy="10" r="7.5" fill="none" stroke={color} strokeWidth={2.4} strokeLinecap="round" strokeDasharray="14 40" />
  </motion.svg>
)

const BLUE = '#0A84FF'

/**
 * A recording, a build or a download, drawn the way the Island draws a live activity: the
 * thing on the left, how long (or how much) on the right. A recording outranks a build,
 * which outranks a download.
 */
const ActivityView: React.FC<{ activity: Activity }> = ({ activity }) => {
  const now = useNowSeconds().getTime()
  const { recording, build, download } = activity
  let left: React.ReactNode
  let right: React.ReactNode
  let spoken: string
  if (recording) {
    spoken = `Screen recording, ${elapsed(recording.since, now)}`
    left = (
      <span className="flex items-center gap-2">
        <span className="relative grid h-[8px] w-[8px] place-items-center">
          <motion.span className="absolute inset-0 rounded-full bg-[#FF453A]" animate={{ scale: [1, 2.4], opacity: [0.6, 0] }} transition={{ duration: 1.2, repeat: Infinity, ease: 'easeOut' }} />
          <span className="h-[8px] w-[8px] rounded-full bg-[#FF453A]" />
        </span>
        <span className="text-[12px] font-semibold tabular-nums leading-none text-[#FF6961]">{elapsed(recording.since, now)}</span>
      </span>
    )
    right = <Word muted>Recording</Word>
  } else if (build) {
    spoken = `${build.name}, building, ${elapsed(build.since, now)}`
    left = (
      <>
        <Hourglass size={14} strokeWidth={2.3} className="mr-2 shrink-0 text-[#0A84FF]" />
        <Word>{build.name}</Word>
      </>
    )
    right = (
      <span className="flex items-center gap-2">
        <span className="text-[12px] font-semibold tabular-nums leading-none text-white/70">{elapsed(build.since, now)}</span>
        <Spinner color={BLUE} />
      </span>
    )
  } else {
    const d = download!
    spoken = `Downloading ${d.name}, ${megabytes(d.bytes)}`
    left = (
      <>
        <Download size={16} strokeWidth={2.4} className="mr-2 shrink-0 text-[#0A84FF]" />
        <Word>{d.name}</Word>
      </>
    )
    right = (
      <span className="flex items-center gap-2">
        <span className="text-[12px] font-semibold tabular-nums leading-none text-white/70">{megabytes(d.bytes)}</span>
        <Spinner color={BLUE} />
      </span>
    )
  }
  return (
    <motion.div
      role="status"
      aria-label={spoken}
      className="flex min-w-0 flex-1 items-center justify-between gap-3"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0, transition: { duration: 0.12 } }}
    >
      <Slot side="left" delay={0.04}>{left}</Slot>
      <Slot side="right" delay={0.1} className="shrink-0">{right}</Slot>
    </motion.div>
  )
}

/** Up to two letters for a sender with no picture. */
const initials = (name: string) =>
  name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => [...word][0].toUpperCase())
    .join('') || '•'

/**
 * A notification, the Island's banner: the sender's initials in a circle with the app's mark
 * on its corner, the sender and "now" on the first line, the message under it.
 */
const NotificationView: React.FC<{ moment: Moment }> = ({ moment }) => (
  <motion.div
    role="alert"
    aria-label={[moment.app, moment.name, moment.body].filter(Boolean).join(', ')}
    className="flex min-w-0 flex-1 items-center gap-3"
    initial={{ opacity: 0 }}
    animate={{ opacity: 1 }}
    exit={{ opacity: 0, transition: { duration: 0.16 } }}
  >
    <motion.span
      className="relative grid h-[38px] w-[38px] shrink-0 place-items-center rounded-full bg-gradient-to-b from-[#9a9aa0] to-[#6b6b72] text-[13px] font-semibold text-white"
      {...fromEdge('left')}
      transition={{ ...pop, delay: 0.05 }}
    >
      {initials(moment.name)}
      {moment.app && (
        <span className="absolute -bottom-[3px] -right-[3px] grid h-[17px] w-[17px] place-items-center rounded-[5px] bg-[#0A84FF] text-[9px] font-bold text-white ring-2 ring-[#0b0b0d]">
          {initials(moment.app)[0]}
        </span>
      )}
    </motion.span>
    <motion.span className="flex min-w-0 flex-1 flex-col gap-[3px]" initial={{ opacity: 0, x: 10 }} animate={{ opacity: 1, x: 0 }} transition={{ ...pop, delay: 0.1 }}>
      <span className="flex items-baseline justify-between gap-2">
        <span className="truncate text-[13px] font-semibold leading-none text-white">{moment.name}</span>
        <span className="shrink-0 text-[11px] font-medium leading-none text-white/45">now</span>
      </span>
      {moment.body && <span className="line-clamp-2 text-[12px] leading-[1.25] text-white/80">{moment.body}</span>}
    </motion.span>
  </motion.div>
)

/**
 * What the notch says when it is closed: the usual status, or for a moment,
 * something that just happened.
 */
export const CollapsedStatus: React.FC<CollapsedStatusProps> = (props) => (
  <AnimatePresence mode="wait" initial={false}>
    {props.moment ? (
      props.moment.kind === 'notification' ? (
        <NotificationView key={`notification:${props.moment.app}:${props.moment.name}:${props.moment.body}`} moment={props.moment} />
      ) : (
        <MomentView key={`${props.moment.kind}:${props.moment.name}`} moment={props.moment} />
      )
    ) : agentsActive(props.agents) ? (
      <AgentsView key="agents" agents={props.agents!} />
    ) : activityActive(props.activity) ? (
      <ActivityView key={`activity:${props.activity!.recording ? 'rec' : props.activity!.build ? 'build' : 'dl'}`} activity={props.activity!} />
    ) : (
      <motion.div
        key="status"
        className="flex min-w-0 flex-1"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0, transition: { duration: 0.12 } }}
      >
        <Status {...props} />
      </motion.div>
    )}
  </AnimatePresence>
)
