import React, { useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { ArrowUpRight, Check, Maximize2, Mic2, Plus } from 'lucide-react'
import { MediaControls } from '../notch/MediaControls'
import { ScrollingText } from '../notch/ScrollingText'
import { Tile, TileLabel } from '../ui/tile'
import { QuickAdd } from './QuickAdd'
import { LyricsPanel } from './LyricsPanel'
import { useLivePosition, useLyrics } from '../../hooks/useLyrics'
import { body, press } from '../../lib/motion'
import { useNow } from '../../hooks/useNow'
import type { NowPlaying } from '../../hooks/useNowPlaying'
import type { TaskStore } from '../../hooks/useTasks'

const spring = { type: 'spring' as const, stiffness: 380, damping: 32 }

export const MEDIA_WIDTH = 328
/** The player with the song's words beside it. */
export const MEDIA_LYRICS_WIDTH = 596
export const TIME_WIDTH = 160
export const TASK_WIDTH = 200

/** Now playing: the art fills the tile's height, the words and controls beside it.
 *  `tint` is the art's own colour, so the card glows with the cover. */
/** A player's id as a name people know: "Spotify", "Chrome", "Edge"… */
const playerName = (id: string) => {
  const lower = id.toLowerCase()
  const known: [string, string][] = [
    ['spotify', 'Spotify'], ['chrome', 'Chrome'], ['msedge', 'Edge'], ['firefox', 'Firefox'], ['brave', 'Brave'],
    ['opera', 'Opera'], ['vlc', 'VLC'], ['zune', 'Media Player'], ['music', 'Music'], ['applemusic', 'Apple Music'],
  ]
  const hit = known.find(([key]) => lower.includes(key))
  if (hit) return hit[1]
  const bare = id.split('!')[0].replace(/\.exe$/i, '').split('.').pop() ?? id
  return bare.charAt(0).toUpperCase() + bare.slice(1)
}

/** Three bars that dance while music plays and lie flat when paused. */
const Bars: React.FC<{ playing: boolean; color: string }> = ({ playing, color }) => {
  const calm = useReducedMotion()
  return (
    <span className="flex h-[9px] items-end gap-[2px]">
      {[0.9, 1.3, 1.05].map((d, i) => (
        <motion.span
          key={i}
          className="w-[2px] rounded-full"
          style={{ background: color, height: calm ? (playing ? `${40 + i * 18}%` : '30%') : undefined }}
          animate={calm ? undefined : playing ? { height: ['35%', '100%', '50%', '35%'] } : { height: '30%' }}
          transition={
            calm || !playing
              ? { duration: 0.2, ease: [0.23, 1, 0.32, 1] }
              : { duration: d, repeat: Infinity, ease: 'easeInOut', delay: i * 0.12 }
          }
        />
      ))}
    </span>
  )
}

const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`

/** A small round button in the corner of the player: lyrics on, lyrics off. */
const CornerButton: React.FC<{ label: string; onPress: () => void; active?: boolean; children: React.ReactNode }> = ({ label, onPress, active, children }) => (
  <motion.button
    type="button"
    aria-label={label}
    title={label}
    whileTap={{ scale: 0.96 }}
    transition={press}
    onClick={(event) => {
      event.stopPropagation()
      onPress()
    }}
    aria-pressed={active}
    className={`grid h-[24px] w-[24px] shrink-0 place-items-center rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 ${
      active ? 'bg-white text-black' : 'bg-white/[0.1] text-white/75 hover:bg-white/[0.18] hover:text-white'
    }`}
  >
    {children}
  </motion.button>
)

/** The player with the lyrics: art, title, progress and controls on the left, the words on the right. */
const LyricsMedia: React.FC<{ media: NowPlaying; tint: string; onClose: () => void }> = ({ media, tint, onClose }) => {
  const lyrics = useLyrics(media, true)
  const { position, duration } = useLivePosition(media, true)
  const share = duration > 0 ? Math.min(1, position / duration) : 0
  return (
    <motion.div
      className="flex h-full items-stretch gap-4"
      initial={{ opacity: 0, scale: 0.97 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={{ opacity: 0, scale: 0.97, transition: { duration: 0.12 } }}
      transition={{ ...body, delay: 0.06 }}
    >
      <div className="flex w-[212px] shrink-0 flex-col justify-between py-0.5">
        <div className="flex items-center gap-2">
          <motion.button
            type="button"
            aria-label="Open the player"
            title="Open the player"
            onClick={(event) => {
              event.stopPropagation()
              void window.bridge?.invoke('media:focus', media.sourceAppId)
            }}
            whileTap={{ scale: 0.94 }}
            className="relative h-[42px] w-[42px] shrink-0 overflow-hidden rounded-[9px] bg-white/[0.06] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2"
          >
            {media.thumbnailUrl && <img src={media.thumbnailUrl} alt="" className="absolute inset-0 h-full w-full object-cover" />}
            <span className="absolute inset-0 rounded-[9px] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.1)]" />
          </motion.button>
          <div className="min-w-0 flex-1">
            <ScrollingText className="text-[13.5px] font-semibold leading-tight text-white">{media.title}</ScrollingText>
            <span className="mt-0.5 block truncate text-[12px] leading-tight text-white/55">{media.artist}</span>
          </div>
          {/* Both sit with the player, so neither lands on the words. The arrow brings the player forward. */}
          <CornerButton label="Hide lyrics" onPress={onClose} active>
            <Mic2 size={12} strokeWidth={2.2} />
          </CornerButton>
          <CornerButton label="Open the player" onPress={() => void window.bridge?.invoke('media:focus', media.sourceAppId)}>
            <ArrowUpRight size={13} strokeWidth={2.4} />
          </CornerButton>
        </div>
        <div>
          <span aria-hidden className="block h-[4px] overflow-hidden rounded-full bg-white/[0.16]">
            <motion.span className="block h-full w-full origin-left rounded-full bg-white/80" initial={false} animate={{ scaleX: share }} transition={{ ease: 'linear', duration: 0.25 }} />
          </span>
          <span className="mt-1 flex justify-between text-[10.5px] font-medium tabular-nums leading-none text-white/55">
            <span>{clock(position)}</span>
            <span>{duration > 0 ? `-${clock(Math.max(0, duration - position))}` : ''}</span>
          </span>
        </div>
        <div className="flex justify-center">
          <MediaControls
            isPlaying={media.isPlaying}
            onPrevious={() => void window.bridge?.invoke('media:key', 'previous')}
            onPlayPause={() => void window.bridge?.invoke('media:key', 'play-pause')}
            onNext={() => void window.bridge?.invoke('media:key', 'next')}
          />
        </div>
      </div>
      <div aria-hidden className="w-px shrink-0 self-stretch bg-white/[0.1]" />
      <div className="relative min-w-0 flex-1">
        <LyricsPanel lyrics={lyrics} position={position} />
      </div>
    </motion.div>
  )
}

export const MediaTile: React.FC<{ media: NowPlaying; tint: string; lyrics?: boolean; onLyrics?: (on: boolean) => void }> = ({ media, tint, lyrics = false, onLyrics }) => (
  <Tile
    width={lyrics ? MEDIA_LYRICS_WIDTH : MEDIA_WIDTH}
    tinted
    glow={`radial-gradient(70% 150% at 14% 50%, rgba(${tint}, 0.4), rgba(${tint}, 0.08) 55%, transparent 78%)`}
  >
    <AnimatePresence mode="popLayout" initial={false}>
    {lyrics ? (
      <LyricsMedia key="lyrics" media={media} tint={tint} onClose={() => onLyrics?.(false)} />
    ) : (
    <motion.div
      key="compact"
      className="flex h-full items-stretch gap-3.5"
      initial={{ opacity: 0, scale: 0.97 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={{ opacity: 0, scale: 0.97, transition: { duration: 0.12 } }}
      transition={body}
    >
      {/* The art is the way in: tap it and the player comes forward, maximised. */}
      <motion.button
        type="button"
        aria-label="Open the player"
        title="Open the player"
        onClick={(event) => {
          event.stopPropagation()
          void window.bridge?.invoke('media:focus', media.sourceAppId)
        }}
        whileTap={{ scale: 0.95 }}
        className="group relative aspect-square h-full shrink-0 overflow-hidden rounded-[12px] bg-white/[0.06] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2"
        animate={{ opacity: media.isPlaying ? 1 : 0.7 }}
        transition={spring}
      >
        {media.thumbnailUrl && (
          <img src={media.thumbnailUrl} alt="" className="absolute inset-0 h-full w-full object-cover" />
        )}
        <div className="absolute inset-0 rounded-[12px] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.1)]" />
        <div className="absolute inset-0 grid place-items-center bg-black/50 opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100">
          <Maximize2 size={16} strokeWidth={2} className="text-white" />
        </div>
      </motion.button>

      <div className="flex min-w-0 flex-1 flex-col justify-between py-0.5">
        <div className="min-w-0">
          {/* Where it is playing, and that it is: the source, with the bars. */}
          <div className="mb-1.5 flex items-center gap-1.5">
            <Bars playing={media.isPlaying} color={`rgb(${tint})`} />
            <span className="truncate text-[11px] font-semibold leading-none text-white/55">
              {media.isPlaying ? playerName(media.sourceAppId) : `Paused · ${playerName(media.sourceAppId)}`}
            </span>
            {onLyrics && (
              <span className="ml-auto">
                <CornerButton label="Show lyrics" onPress={() => onLyrics(true)}>
                  <Mic2 size={12} strokeWidth={2.2} />
                </CornerButton>
              </span>
            )}
          </div>
          <ScrollingText className="text-[17px] font-semibold leading-tight tracking-[-0.01em] text-white">
            {media.title}
          </ScrollingText>
          <span className="mt-0.5 block truncate text-[13px] leading-tight text-white/50">{media.artist}</span>
        </div>
        {/* Left, in line with the words; the buttons' own padding is pulled back so the first icon lines up. */}
        <div className="-ml-2 flex justify-start">
          <MediaControls
            isPlaying={media.isPlaying}
            onPrevious={() => void window.bridge?.invoke('media:key', 'previous')}
            onPlayPause={() => void window.bridge?.invoke('media:key', 'play-pause')}
            onNext={() => void window.bridge?.invoke('media:key', 'next')}
          />
        </div>
      </div>
    </motion.div>
    )}
    </AnimatePresence>
  </Tile>
)

const partOfDay = (now: Date) => {
  const hour = now.getHours()
  return hour < 5 ? 'night' : hour < 12 ? 'morning' : hour < 17 ? 'afternoon' : hour < 21 ? 'evening' : 'night'
}

/** The time, when there is no music to lead with. */
export const TimeTile: React.FC = () => {
  const now = useNow()

  return (
    <Tile width={TIME_WIDTH}>
      {/* Stacked and centred: a clock is read, not scanned. */}
      <div className="flex h-full flex-col justify-center">
        <TileLabel>{`${now.toLocaleDateString(undefined, { weekday: 'long' })} ${partOfDay(now)}`}</TileLabel>
        <span className="mt-2 block text-[32px] font-semibold leading-none tracking-[-0.04em] text-white">
          {now.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit', hour12: true })}
        </span>
        <span className="mt-2 block text-[11.5px] font-medium leading-none text-white/50">
          {now.toLocaleDateString(undefined, { day: 'numeric', month: 'long' })}
        </span>
      </div>
    </Tile>
  )
}

/** How many open tasks the card lists before it says "N more". */
const SHOWN = 3

/**
 * Tasks, the way the Reminders widget does it: a coloured title and a count,
 * then the next few as rows with a round checkbox. Ticking one fills the
 * circle, strikes the text, and lets the row slide away a beat later, so the
 * list settles rather than jumps.
 */
export const TaskTile: React.FC<{ tasks: TaskStore; accent: string }> = ({ tasks, accent }) => {
  const open = tasks.tasks.filter((task) => !task.done)
  const [adding, setAdding] = useState(false)
  const [ticked, setTicked] = useState<string[]>([])

  const tick = (id: string) => {
    if (ticked.includes(id)) return
    setTicked((t) => [...t, id])
    setTimeout(() => {
      tasks.toggle(id)
      setTicked((t) => t.filter((x) => x !== id))
    }, 420)
  }

  return (
    <Tile width={TASK_WIDTH}>
      <div className="flex h-full flex-col">
        <div className="mb-2 flex items-center justify-between">
          <span className="flex items-baseline gap-1.5 leading-none">
            <span className="text-[12px] font-semibold" style={{ color: accent }}>
              {adding ? 'New task' : 'Tasks'}
            </span>
            {!adding && open.length > 0 && (
              <span className="text-[12px] font-semibold tabular-nums text-white/65">{open.length}</span>
            )}
          </span>
          {!adding && (
            <motion.button
              type="button"
              aria-label="Add a task"
              whileTap={{ scale: 0.88 }}
              onClick={(event) => {
                event.stopPropagation()
                setAdding(true)
              }}
              className="-mr-1 grid h-[22px] w-[22px] place-items-center rounded-full text-white/60 transition-colors hover:bg-white/[0.1] hover:text-white focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1"
            >
              <Plus size={13} strokeWidth={2.4} />
            </motion.button>
          )}
        </div>

        {adding ? (
          <QuickAdd tasks={tasks} onDone={() => setAdding(false)} className="mt-1" />
        ) : open.length === 0 ? (
          <motion.div
            initial={{ opacity: 0, scale: 0.96 }}
            animate={{ opacity: 1, scale: 1 }}
            className="flex flex-1 flex-col items-center justify-center gap-1.5 pb-2"
          >
            <span className="grid h-[26px] w-[26px] place-items-center rounded-full" style={{ background: accent }}>
              {tasks.tasks.length === 0 ? <Plus size={14} strokeWidth={3} className="text-black" /> : <Check size={14} strokeWidth={3} className="text-black" />}
            </span>
            <span className="text-[12.5px] font-medium text-white/85">{tasks.tasks.length === 0 ? 'No tasks yet' : 'All done'}</span>
          </motion.div>
        ) : (
          <div className="-mr-1 flex min-h-0 flex-1 flex-col overflow-y-auto pr-1 [scrollbar-width:none]">
            <AnimatePresence initial={false}>
              {open.slice(0, SHOWN).map((task) => {
                const done = ticked.includes(task.id)
                return (
                  <motion.button
                    key={task.id}
                    type="button"
                    layout
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, x: 12, transition: { duration: 0.18 } }}
                    transition={spring}
                    onClick={(event) => {
                      event.stopPropagation()
                      tick(task.id)
                    }}
                    className="group/row flex min-h-[26px] min-w-0 shrink-0 items-start gap-2 rounded-[6px] py-[4px] text-left focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1"
                  >
                    <span
                      className={`mt-[-1px] grid h-[15px] w-[15px] shrink-0 place-items-center rounded-full border-[1.5px] transition-colors duration-150 ${
                        done ? '' : 'border-white/30 group-hover/row:border-white/60'
                      }`}
                      style={done ? { borderColor: accent, background: accent } : undefined}
                    >
                      {done && (
                        <motion.span initial={{ opacity: 0, scale: 0.92 }} animate={{ opacity: 1, scale: 1 }} transition={{ type: 'spring', stiffness: 600, damping: 20 }}>
                          <Check size={9} strokeWidth={3.4} className="text-black" />
                        </motion.span>
                      )}
                    </span>
                    {/* Long tasks wrap as a paragraph; ticked, the text is struck through on every line. */}
                    <span
                      className={`min-w-0 break-words text-[12.5px] leading-snug transition-colors duration-200 ${
                        done ? 'text-white/55 line-through decoration-white/45' : 'text-white/90'
                      }`}
                    >
                      {task.label}
                    </span>
                  </motion.button>
                )
              })}
            </AnimatePresence>
            {open.length > SHOWN && (
              <span className="mt-0.5 pl-[23px] text-[11px] font-medium text-white/65">{open.length - SHOWN} more</span>
            )}
          </div>
        )}
      </div>
    </Tile>
  )
}
