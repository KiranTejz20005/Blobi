import React from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { BatteryLow, Bluetooth, Camera, Check, Download, Folder, Hammer, Hourglass, Sun, Mic, Moon, Volume1, Volume2, VolumeX, Wifi, Zap } from 'lucide-react'
import { Ring as Gauge, Rolling } from '../ui/widgetParts'
import { barSlot, contentReveal, easeOut, fromEdge, glide, pop, textSwap } from '../../lib/motion'
import { AnimatedPhrase } from './AnimatedPhrase'
import { ScrollingText } from './ScrollingText'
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
import { formatScreenTime } from '../../hooks/useScreenTime'
import type { AgentSession } from '../../hooks/useAgents'
import { RateLimitPill } from './RateLimitPill'
import type { Activity } from '../../lib/liveActivity'
import { agentRunning, type BarPeek } from '../../lib/barPeek'
import { simpleMediaTitle } from '../../lib/mediaLabel'

export type { Activity } from '../../lib/liveActivity'
export { NO_ACTIVITY, activityActive } from '../../lib/liveActivity'
export type { BarPeek } from '../../lib/barPeek'
export { agentRunning, agentsActive, barPeekOptions } from '../../lib/barPeek'

/** Three bars that only move while audio is playing. Held still (mid-height) under reduced motion. */
const Pulse: React.FC = () => {
  const calm = useReducedMotion()
  return (
  <div className="flex items-end gap-[2px] h-[10px]" aria-hidden>
    {[
      { h: ['25%', '85%', '35%', '25%'], d: 0.75, delay: 0 },
      { h: ['40%', '100%', '55%', '40%'], d: 0.95, delay: 0.15 },
      { h: ['25%', '70%', '90%', '25%'], d: 0.85, delay: 0.05 },
      { h: ['30%', '90%', '40%', '30%'], d: 1.05, delay: 0.2 },
    ].map((bar, index) => (
      <motion.span
        key={index}
        className="w-[2px] rounded-full bg-[#34C759]"
        animate={{ height: calm ? '55%' : bar.h }}
        transition={calm ? { duration: 0 } : { duration: bar.d, repeat: Infinity, ease: 'easeInOut', delay: bar.delay }}
      />
    ))}
  </div>
  )
}

/**
 * Something that just happened, for the bar to show for a beat: a device
 * connecting, an app taking the microphone or camera, the battery changing, a
 * focus session starting. Each lays out the way the Island's compact view does:
 * something on the left, its status on the right.
 */
export type Moment = {
  kind: 'headphones' | 'wifi' | 'bluetooth' | 'mic' | 'camera' | 'battery' | 'charging' | 'focus' | 'focus-off' | 'volume' | 'brightness' | 'download-done' | 'notification' | 'full' | 'update' | 'file-received'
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
const FOCUS = '#BF5AF2'
const GOOD = '#34C759'
/** The earbuds and the plain glyphs: a soft white, not the full one. */
const INK = '#E5E5EA'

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
  <AnimatedPhrase
    phrase={String(children)}
    className={`truncate text-[13px] font-semibold leading-none ${muted ? 'text-white/60' : 'text-white'}`}
    style={color ? { color } : undefined}
  />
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
    case 'file-received':
      // Drawn by NotificationView or AirDropReceivedView, not this two-slot layout.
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
  /** Wheel-selected live activity when several run at once. */
  barPeek?: BarPeek | null
}

/** How wide the closed notch grows while it shows agents. */
export const AGENTS_WIDTH = 300

/** The Island's privacy colours: orange for the microphone, green for the camera. */
export const MIC = '#FF9500'
export const CAMERA = '#34C759'
/** The phone's low-battery red. */
export const LOW = '#FF453A'
/** At or under this, the bar keeps the charge in view. */
export const LOW_LEVEL = 0.2

/** Apple-style compact date for the left side when idle and time is on the right. */
const DateBadge: React.FC = () => {
  const now = useNow()
  const weekday = now.toLocaleDateString('en-US', { weekday: 'short' })
  const day = String(now.getDate())
  return (
    <span className="flex items-baseline gap-[3px] whitespace-nowrap">
      <AnimatedPhrase phrase={weekday} className="t-bar-primary" />
      <Rolling value={day} className="t-bar-secondary" />
    </span>
  )
}

/** The clock, 12-hour, with a small AM/PM. */
const Clock: React.FC = () => {
  const { clock, meridiem } = time12(useNow())
  return (
    <span className="flex items-baseline gap-[3px] whitespace-nowrap">
      <Rolling value={clock} className="t-bar-primary" />
      <AnimatedPhrase phrase={meridiem} className="t-bar-secondary" />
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
  const calm = useReducedMotion()
  const dots = [privacy.camera && CAMERA, privacy.mic && MIC].filter(Boolean) as string[]
  const low = Boolean(battery?.supported && !battery.charging && battery.level <= LOW_LEVEL)
  const slot = barSlot(calm ?? false)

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
        <RateLimitPill limits={limits} />
      )}
      <AnimatePresence>
        {low && battery && (
          <motion.span
            key="battery"
            aria-label="Battery low"
            {...slot}
            className="flex items-center gap-1 whitespace-nowrap text-[11px] font-semibold tabular-nums"
            style={{ color: LOW }}
          >
            <BatteryLow size={12} strokeWidth={2.2} />
            <Rolling value={`${Math.round(battery.level * 100)}%`} />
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
            initial={{ scale: 0.85, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            exit={{ scale: 0.85, opacity: 0 }}
            transition={pop}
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

const elapsed = (since: number, now: number) => {
  const total = Math.max(0, Math.floor((now - since) / 1000))
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`
}

const SOURCE_LABEL: Record<AgentSession['source'], string> = {
  claude: 'Claude',
  cursor: 'Cursor',
  codex: 'Codex',
  antigravity: 'Antigravity',
}

/** One-line summary when the user wheels to the agents peek. */
const AgentsPeek: React.FC<{ agents?: AgentSession[]; slot: ReturnType<typeof barSlot> }> = ({ agents, slot }) => {
  const active = (agents ?? []).filter(agentRunning)
  const one = active[0]
  const label = one
    ? `${SOURCE_LABEL[one.source]} · ${one.state === 'waiting' ? 'needs you' : one.state === 'working' ? 'working' : one.state}`
    : `${active.length} agents`
  return (
    <motion.div key="agents" {...slot} className="min-w-0 flex-1">
      <AnimatedPhrase phrase={label} className="truncate text-[12px] font-semibold text-white/85" />
    </motion.div>
  )
}

/** Compact activity line for wheel peek (recording / build / download). */
const ActivityPeek: React.FC<{ peek: 'recording' | 'build' | 'download'; activity: Activity; slot: ReturnType<typeof barSlot> }> = ({
  peek,
  activity,
  slot,
}) => {
  const now = useNowSeconds().getTime()
  if (peek === 'recording' && activity.recording) {
    return (
      <motion.div key="peek-rec" {...slot} className="flex min-w-0 flex-1 items-center gap-2">
        <span className="h-[7px] w-[7px] shrink-0 rounded-full bg-[var(--color-ios-red)]" />
        <AnimatedPhrase phrase={`Recording · ${elapsed(activity.recording.since, now)}`} className="truncate text-[12px] font-semibold text-white/85" />
      </motion.div>
    )
  }
  if (peek === 'build' && activity.build) {
    return (
      <motion.div key="peek-build" {...slot} className="flex min-w-0 flex-1 items-center gap-2">
        <Hammer size={13} className="shrink-0 text-[#0A84FF]" strokeWidth={2.4} />
        <AnimatedPhrase phrase={formatBuildName(activity.build.name)} className="truncate text-[12px] font-semibold text-white/85" />
      </motion.div>
    )
  }
  if (peek === 'download' && activity.download) {
    return (
      <motion.div key="peek-dl" {...slot} className="flex min-w-0 flex-1 items-center gap-2">
        <Download size={13} className="shrink-0 text-[#0A84FF]" strokeWidth={2.4} />
        <AnimatedPhrase phrase={activity.download.name} className="truncate text-[12px] font-semibold text-white/85" />
      </motion.div>
    )
  }
  return null
}

/** Closed bar while music plays: one row — art + title — so it fits the 30px bar. */
const PlayingStatus: React.FC<{ nowPlaying: NowPlaying }> = ({ nowPlaying }) => {
  const calm = useReducedMotion()
  const slot = barSlot(calm ?? false)
  const label = simpleMediaTitle(nowPlaying.title, nowPlaying.artist)

  return (
    <motion.div key="playing" {...slot} className="flex min-w-0 flex-1 items-center gap-2">
      {nowPlaying.thumbnailUrl ? (
        <motion.img
          layout
          src={nowPlaying.thumbnailUrl}
          alt=""
          initial={{ opacity: 0, transform: 'scale(0.92)' }}
          animate={{ opacity: 1, transform: 'scale(1)' }}
          transition={pop}
          className="h-[16px] w-[16px] shrink-0 rounded-[4px] object-cover ring-1 ring-white/12"
        />
      ) : (
        <Pulse />
      )}
      <ScrollingText className="t-bar-primary min-w-0 flex-1 text-[11px] font-semibold leading-none text-white/88" speed={22} pause={2.5}>
        {label}
      </ScrollingText>
    </motion.div>
  )
}

/**
 * What the notch says when it is closed.
 *
 * One thing at a time, most urgent first: a focus session running, then
 * music (art, title, synced lyric line), then what is left to do.
 */
const Status: React.FC<CollapsedStatusProps> = ({
  nowPlaying,
  timer,
  avatar,
  right,
  screenMs,
  limits,
  privacy,
  battery,
  activity,
  agents,
  barPeek,
}) => {
  const calm = useReducedMotion()
  const slot = barSlot(calm ?? false)
  // Music keeps the bar; a focus session beside it moves to the circle next to the notch.
  const playing = Boolean(nowPlaying?.isPlaying)
  const paused = !timer.isRunning && timer.remainingMs > 0 && !timer.finished
  const focusing = (timer.isRunning || paused) && !playing
  const isPlaying = playing
  const idle = !focusing && !isPlaying

  // In Apple design, the right side consistently honors the user's selected metric
  // (Time, AI, or Screen time). When idle and right === 'time', Time belongs on the
  // right, leaving the left for the contextual date indicator.
  const timeOnLeft = !idle ? false : right !== 'time'

  const showPrivacyRight =
    isPlaying && (privacy.camera || privacy.mic || (battery?.supported && !battery.charging && battery.level <= LOW_LEVEL))

  const focusBlock = (
    <motion.div key="focus" {...slot} className="flex min-w-0 flex-1 items-center gap-1.5">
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
          animate={{ strokeDashoffset: 2 * Math.PI * 4.5 * (timer.durationMs ? timer.remainingMs / timer.durationMs : 1), opacity: paused ? 0.45 : 1 }}
          transition={{ ease: 'linear', duration: 0.3 }}
        />
      </svg>
      <Rolling
        value={clock(timer.remainingMs)}
        className={`text-[12px] font-semibold whitespace-nowrap transition-colors ${paused ? 'text-white/45' : 'text-white/80'}`}
      />
      <AnimatePresence initial={false}>
        {paused && (
          <motion.span
            key="paused"
            initial={{ opacity: 0, transform: 'scale(0.92)' }}
            animate={{ opacity: 1, transform: 'scale(1)' }}
            exit={{ opacity: 0, transform: 'scale(0.92)' }}
            transition={textSwap}
            className="rounded-full bg-white/[0.08] px-1 py-0.2 text-[8.5px] font-bold text-white/50 tracking-wider"
          >
            PAUSED
          </motion.span>
        )}
      </AnimatePresence>
    </motion.div>
  )

  const peekLeft = () => {
    if (!barPeek) return null
    switch (barPeek) {
      case 'music':
        return nowPlaying?.isPlaying ? <PlayingStatus nowPlaying={nowPlaying} /> : null
      case 'focus':
        return timer.isRunning || paused ? focusBlock : null
      case 'agents':
        return <AgentsPeek agents={agents} slot={slot} />
      case 'recording':
      case 'build':
      case 'download':
        return activity ? <ActivityPeek peek={barPeek} activity={activity} slot={slot} /> : null
      default:
        return null
    }
  }

  if (barPeek) {
    const left = peekLeft()
    const musicPeek = barPeek === 'music'
    return (
      <div className="flex min-w-0 flex-1 items-center justify-between gap-2">
        <div className="flex min-w-0 flex-1 items-center">
          <AnimatePresence mode="wait">{left && <React.Fragment key={barPeek}>{left}</React.Fragment>}</AnimatePresence>
        </div>
        {!musicPeek && <Right right={right} screenMs={screenMs} timeOnLeft={false} limits={limits} privacy={privacy} battery={battery} />}
        {musicPeek && showPrivacyRight && (
          <Right right="time" screenMs={screenMs} timeOnLeft limits={[]} privacy={privacy} battery={battery} />
        )}
      </div>
    )
  }

  return (
    <div className="flex min-w-0 flex-1 items-center justify-between gap-2">
      <div className={`flex min-w-0 items-center gap-2 ${isPlaying ? 'flex-1' : ''}`}>
        <AnimatePresence mode="popLayout">
          {idle && (
            <motion.div key={timeOnLeft ? 'time' : 'date'} {...slot} className="min-w-0">
              {timeOnLeft ? <Clock /> : <DateBadge />}
            </motion.div>
          )}
        </AnimatePresence>

        <AnimatePresence mode="popLayout">{focusing && focusBlock}</AnimatePresence>

        <AnimatePresence mode="popLayout">
          {isPlaying && nowPlaying && <PlayingStatus nowPlaying={nowPlaying} />}
        </AnimatePresence>
      </div>

      {!isPlaying && (
        <Right right={right} screenMs={screenMs} timeOnLeft={timeOnLeft} limits={limits} privacy={privacy} battery={battery} />
      )}
      {showPrivacyRight && (
        <Right right="time" screenMs={screenMs} timeOnLeft limits={[]} privacy={privacy} battery={battery} />
      )}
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
      exit={{ opacity: 0, transition: { duration: 0.12, ease: easeOut } }}
      transition={contentReveal}
    >
      <Slot side="left" delay={0.05}>{left}</Slot>
      <Slot side="right" delay={0.12} className="shrink-0">{right}</Slot>
    </motion.div>
  )
}

/** What can be running, most urgent first. */
export type LiveKind = 'recording' | 'build' | 'download' | 'focus' | 'agents'

export const formatBuildName = (raw?: string | null): string => {
  if (!raw) return 'Project Build'
  const trimmed = raw.trim()
  if (/^node(\s*build)?$/i.test(trimmed)) return 'Next.js App'
  if (/cargo/i.test(trimmed)) return 'Cargo Project'
  if (/dotnet|msbuild|solution/i.test(trimmed)) return 'Solution Build'
  if (/vite/i.test(trimmed)) return 'Vite App'
  if (/webpack/i.test(trimmed)) return 'Web Bundle'
  if (/electron/i.test(trimmed)) return 'Desktop Package'
  return trimmed
}

/**
 * The notch splits like the Island does: it keeps one thing, and a second running thing gets
 * its own circle beside it. Coding agents reside in their dedicated satellite circle;
 * the main notch displays system activities (recording, build, download, focus).
 */
export const splitLive = (p: { nowPlaying: NowPlaying | null; timer: Timer; agents?: AgentSession[]; activity?: Activity }) => {
  const live: LiveKind[] = []

  // 1. Hardware recording
  if (p.activity?.recording) live.push('recording')

  // 2. Real builds & downloads
  if (p.activity?.build) live.push('build')
  if (p.activity?.download) live.push('download')

  // 3. Focus timer
  const timerActive = p.timer.isRunning || (!p.timer.isRunning && p.timer.remainingMs > 0 && !p.timer.finished)
  if (timerActive) live.push('focus')

  const split: { main: LiveKind | null; side: LiveKind | null } = p.nowPlaying?.isPlaying
    ? { main: null, side: live[0] ?? null }
    : { main: live[0] ?? null, side: live[1] ?? null }

  // A finished session wants an answer (again, or done): it holds the circle until it gets one.
  return p.timer.finished && !p.timer.isRunning ? { ...split, side: 'focus' as LiveKind } : split
}

/** The closed notch's size while it shows a notification: two lines, like the Island's banner. */
export const NOTIFICATION_WIDTH = 380
export const NOTIFICATION_HEIGHT = 64
/** Closed pill when showing compact now playing (title + lyric). */
/** Wide enough for art + scrolling title only (no clock on the right). */
export const PLAYING_WIDTH = 248

const megabytes = (bytes: number) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(0.1, bytes / 1e6).toFixed(1)} MB`)

/** A ring that turns while something is under way and its end is unknown. */
const Spinner: React.FC<{ color: string }> = ({ color }) => {
  const calm = useReducedMotion()
  return (
  <motion.svg viewBox="0 0 20 20" width={18} height={18} aria-hidden animate={calm ? undefined : { rotate: 360 }} transition={calm ? { duration: 0 } : { duration: 0.9, repeat: Infinity, ease: 'linear' }}>
    <circle cx="10" cy="10" r="7.5" fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth={2.4} />
    <circle cx="10" cy="10" r="7.5" fill="none" stroke={color} strokeWidth={2.4} strokeLinecap="round" strokeDasharray="14 33.12" />
  </motion.svg>
  )
}

const BLUE = '#0A84FF'

/**
 * A recording, a build or a download, drawn the way the Island draws a live activity: the
 * thing on the left, how long (or how much) on the right. A recording outranks a build,
 * which outranks a download.
 */
const ActivityView: React.FC<{ activity: Activity }> = ({ activity }) => {
  const now = useNowSeconds().getTime()
  const calm = useReducedMotion()
  const { recording, build, download } = activity
  let left: React.ReactNode
  let right: React.ReactNode
  let spoken: string
  if (recording) {
    spoken = `Screen recording, ${elapsed(recording.since, now)}`
    left = (
      <span className="flex items-center gap-2">
        <span className="relative grid h-[10px] w-[10px] place-items-center">
          {/* Reduced motion: a still halo instead of expanding rings. */}
          <motion.span
            className="absolute inset-0 rounded-full bg-[var(--color-ios-red)]"
            animate={calm ? { scale: 1.6, opacity: 0.25 } : { scale: [1, 2.6], opacity: [0.65, 0] }}
            transition={calm ? { duration: 0 } : { duration: 1.4, repeat: Infinity, ease: 'easeOut' }}
          />
          {!calm && (
            <motion.span
              className="absolute inset-0 rounded-full bg-[var(--color-ios-red)]"
              animate={{ scale: [1, 1.8], opacity: [0.4, 0] }}
              transition={{ duration: 1.4, delay: 0.35, repeat: Infinity, ease: 'easeOut' }}
            />
          )}
          <span className="h-[7px] w-[7px] rounded-full bg-[var(--color-ios-red)] shadow-[0_0_8px_var(--color-ios-red)]" />
        </span>
        <Rolling value={elapsed(recording.since, now)} className="text-[12px] font-semibold leading-none text-[var(--color-ios-red)]" />
      </span>
    )
    right = (
      <span className="rounded-full bg-[var(--color-ios-red)]/15 border border-[color:var(--color-ios-red)]/30 px-2 py-0.5 text-[10px] font-bold text-[var(--color-ios-red)] tracking-wider">
        REC
      </span>
    )
  } else if (build) {
    const buildName = formatBuildName(build.name)
    spoken = `${buildName}, building, ${elapsed(build.since, now)}`
    left = (
      <span className="flex items-center gap-2">
        <motion.span
          animate={calm ? { rotate: 0 } : { rotate: 360 }}
          transition={calm ? { duration: 0 } : { duration: 2.5, repeat: Infinity, ease: 'linear' }}
          className="text-[#0A84FF] shrink-0"
        >
          <Hammer size={14} strokeWidth={2.4} />
        </motion.span>
        <Word>{buildName}</Word>
      </span>
    )
    right = (
      <span className="flex items-center gap-2">
        <Rolling value={elapsed(build.since, now)} className="text-[12px] font-semibold leading-none text-white/80" />
        <Spinner color={BLUE} />
      </span>
    )
  } else {
    const d = download!
    spoken = `Downloading ${d.name}, ${megabytes(d.bytes)}`
    left = (
      <span className="flex items-center gap-2">
        <motion.span
          animate={calm ? { y: 0 } : { y: [0, 2, 0] }}
          transition={calm ? { duration: 0 } : { duration: 1.2, repeat: Infinity, ease: 'easeInOut' }}
          className="text-[#0A84FF] shrink-0"
        >
          <Download size={15} strokeWidth={2.4} />
        </motion.span>
        <Word>{d.name}</Word>
      </span>
    )
    right = (
      <span className="flex items-center gap-2">
        <Rolling value={megabytes(d.bytes)} className="text-[12px] font-semibold leading-none text-white/80" />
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
        <AnimatedPhrase phrase={moment.name} className="truncate text-[13px] font-semibold leading-none text-white" />
        <span className="shrink-0 text-[11px] font-medium leading-none text-white/45">now</span>
      </span>
      {moment.body && (
        <AnimatedPhrase phrase={moment.body} className="line-clamp-2 text-[12px] leading-[1.25] text-white/80" />
      )}
    </motion.span>
  </motion.div>
)

/**
 * Authentic Apple Dynamic Island AirDrop Transfer Presentation:
 * Concentric animated radar waves, file metadata, and direct action pills (Open / Folder).
 */
const AirDropReceivedView: React.FC<{ moment: Moment }> = ({ moment }) => {
  const calm = useReducedMotion()
  const isSent = moment.app === 'sent'
  const accentColor = isSent ? '#34C759' : '#0A84FF'
  const title = isSent ? 'AirDrop Sent' : 'AirDrop Received'
  const badgeText = isSent ? 'PHONE' : 'FROM PHONE'

  return (
    <motion.div
      role="alert"
      aria-label={`${title}: ${moment.name}, ${moment.detail || ''}`}
      className="flex min-w-0 flex-1 items-center justify-between gap-3 px-1"
      initial={{ opacity: 0, scale: 0.95 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={{ opacity: 0, scale: 0.95, transition: { duration: 0.16 } }}
      transition={{ type: 'spring', stiffness: 420, damping: 28 }}
    >
      <div className="flex min-w-0 items-center gap-2.5">
        <div className="relative grid h-[32px] w-[32px] shrink-0 place-items-center">
          {/* Animated concentric radar rings */}
          <motion.span
            className="absolute inset-0 rounded-full border"
            style={{ borderColor: `${accentColor}70` }}
            animate={calm ? { scale: 1.25, opacity: 0.5 } : { scale: [0.85, 1.45], opacity: [0.8, 0] }}
            transition={calm ? { duration: 0 } : { duration: 1.8, repeat: Infinity, ease: 'easeOut' }}
          />
          {!calm && (
            <motion.span
              className="absolute inset-0 rounded-full border"
              style={{ borderColor: `${accentColor}40` }}
              animate={{ scale: [0.85, 1.3], opacity: [0.7, 0] }}
              transition={{ duration: 1.8, delay: 0.6, repeat: Infinity, ease: 'easeOut' }}
            />
          )}
          {/* Central glyph badge */}
          <div
            className="grid h-[28px] w-[28px] place-items-center rounded-full text-white shadow-md"
            style={{
              background: isSent
                ? 'linear-gradient(135deg, #34C759 0%, #30D5A0 100%)'
                : 'linear-gradient(135deg, #007AFF 0%, #5AC8FA 100%)',
              boxShadow: `0 0 12px ${accentColor}80`,
            }}
          >
            {isSent ? (
              <Check size={14} strokeWidth={3} />
            ) : (
              <motion.div
                animate={calm ? { y: 0 } : { y: [0, 2, 0] }}
                transition={calm ? { duration: 0 } : { duration: 1.4, repeat: Infinity, ease: 'easeInOut' }}
              >
                <Download size={14} strokeWidth={2.6} />
              </motion.div>
            )}
          </div>
        </div>

        {/* Text descriptions */}
        <div className="flex min-w-0 flex-col justify-center">
          <div className="flex items-center gap-1.5 leading-none">
            <AnimatedPhrase phrase={title} className="text-[12px] font-semibold text-white tracking-tight" />
            <span
              className="rounded-full px-1.5 py-0.5 text-[8.5px] font-bold tracking-wide"
              style={{
                background: `${accentColor}25`,
                color: isSent ? '#30D5A0' : '#5AC8FA',
              }}
            >
              {badgeText}
            </span>
          </div>
          <div className="mt-1 flex items-center gap-1.5 text-[11px] text-white/70 leading-none">
            <AnimatedPhrase phrase={moment.name} className="truncate max-w-[150px] font-medium text-white/90" />
            {moment.detail && (
              <AnimatedPhrase phrase={`• ${moment.detail}`} className="shrink-0 text-white/45" />
            )}
          </div>
        </div>
      </div>

      {/* Action pill buttons */}
      <div className="flex shrink-0 items-center gap-1.5" onClick={(e) => e.stopPropagation()}>
        {moment.body && !isSent && (
          <>
            <motion.button
              type="button"
              whileTap={{ scale: 0.96 }}
              onClick={() => {
                if (moment.body) {
                  window.bridge?.invoke('phone:open-file', moment.body)
                }
              }}
              className="flex items-center gap-1 rounded-full bg-white/15 [@media(hover:hover)]:hover:bg-white/25 active:bg-white/30 px-3 py-1 text-[11px] font-semibold text-white shadow-xs transition-[background-color,transform] duration-150 ease-out"
            >
              Open
            </motion.button>
            <motion.button
              type="button"
              whileTap={{ scale: 0.96 }}
              title="Show in Folder"
              onClick={() => {
                if (moment.body) {
                  window.bridge?.invoke('phone:show-in-folder', moment.body)
                }
              }}
              className="grid h-[24px] w-[24px] place-items-center rounded-full bg-white/10 [@media(hover:hover)]:hover:bg-white/20 text-white/70 [@media(hover:hover)]:hover:text-white transition-[background-color,color,transform] duration-150 ease-out"
            >
              <Folder size={12} strokeWidth={2.4} />
            </motion.button>
          </>
        )}
        {isSent && (
          <span className="text-[11px] font-semibold text-[#34C759] px-2 py-0.5">
            Done
          </span>
        )}
      </div>
    </motion.div>
  )
}

/**
 * What the notch says when it is closed: the usual status, or for a moment,
 * something that just happened. Coding agents have their own separate satellite island;
 * the main notch stays focused on moments, system activities, and the bar.
 */
export const CollapsedStatus: React.FC<CollapsedStatusProps> = (props) => {
  const { main } = splitLive(props)
  return (
  <AnimatePresence mode="wait" initial={false}>
    {props.moment ? (
      props.moment.kind === 'notification' ? (
        <NotificationView key={`notification:${props.moment.app}:${props.moment.name}:${props.moment.body}`} moment={props.moment} />
      ) : props.moment.kind === 'file-received' ? (
        <AirDropReceivedView key={`file:${props.moment.name}`} moment={props.moment} />
      ) : (
        <MomentView key={`${props.moment.kind}:${props.moment.name}`} moment={props.moment} />
      )
    ) : main === 'recording' || main === 'build' || main === 'download' ? (
      <ActivityView key={`activity:${main}`} activity={props.activity!} />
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
}
