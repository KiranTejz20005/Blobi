import React, { useEffect, useMemo, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import {
  Bluetooth,
  Calculator,
  LayoutGrid,
  Lock,
  MonitorUp,
  Moon,
  Pause,
  Play,
  Radio,
  Settings,
  SkipBack,
  SkipForward,
  Sun,
  Timer,
  Volume1,
  Volume2,
  VolumeX,
  Wifi,
} from 'lucide-react'
import { contentReveal, easeOut, press, stagger as staggerDelay } from '../../lib/motion'
import { simpleMediaTitle } from '../../lib/mediaLabel'
import { AppleSlider } from '../ui/AppleSlider'
import { NotchAnchoredPanel, useAnchorRect } from './NotchAnchoredPanel'
import type { BatteryState } from '../../hooks/useBattery'
import type { NowPlaying } from '../../hooks/useNowPlaying'
import type { PrivacyState } from '../../hooks/usePrivacy'

interface VolumeState {
  level: number
  muted: boolean
}

interface MacControlCenterProps {
  open: boolean
  onClose: () => void
  onOpenSettings: () => void
  privacy: PrivacyState
  battery?: BatteryState
  nowPlaying: NowPlaying | null
  triggerRef: React.RefObject<HTMLButtonElement | null>
}

const ccExit = { duration: 0.14, ease: easeOut }

/** macOS-style Control Center glyph (two horizontal sliders), not Apple assets. */
export const ControlCenterIcon: React.FC<{ className?: string; size?: number }> = ({ className = '', size = 13 }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden className={className}>
    <line x1="2" y1="5" x2="14" y2="5" stroke="currentColor" strokeWidth="1.35" strokeLinecap="round" />
    <rect x="9" y="3.35" width="3.2" height="3.3" rx="1" fill="currentColor" />
    <line x1="2" y1="11" x2="14" y2="11" stroke="currentColor" strokeWidth="1.35" strokeLinecap="round" />
    <rect x="4.5" y="9.35" width="3.2" height="3.3" rx="1" fill="currentColor" />
  </svg>
)

const Tile: React.FC<{ className?: string; children: React.ReactNode; style?: React.CSSProperties }> = ({
  className = '',
  children,
  style,
}) => (
  <div
    className={`rounded-[14px] border border-white/[0.08] bg-white/[0.12] shadow-[inset_0_1px_0_rgba(255,255,255,0.06)] ${className}`}
    style={style}
  >
    {children}
  </div>
)

const StackConnect: React.FC<{
  label: string
  detail: string
  active?: boolean
  icon: React.ReactNode
  onClick: () => void
}> = ({ label, detail, active, icon, onClick }) => (
  <button
    type="button"
    onClick={onClick}
    className={`flex min-h-[48px] w-full items-center gap-2 rounded-[14px] border border-white/[0.06] px-2 py-1.5 text-left transition-[background-color,transform] duration-150 ease-out enabled:active:scale-[0.96] ${
      active ? 'bg-white/[0.28]' : 'bg-white/[0.12] [@media(hover:hover)]:hover:bg-white/[0.16]'
    }`}
  >
    <span className="grid h-7 w-7 shrink-0 place-items-center rounded-full bg-[#007aff] text-white shadow-sm">{icon}</span>
    <span className="min-w-0 flex-1 leading-tight">
      <span className="block text-[12px] font-semibold text-white">{label}</span>
      <span className="line-clamp-1 text-[10px] text-white/55">{detail}</span>
    </span>
  </button>
)

const MiniSquare: React.FC<{ label: string; onClick: () => void; children: React.ReactNode }> = ({ label, onClick, children }) => (
  <button
    type="button"
    aria-label={label}
    onClick={onClick}
    className="grid h-[42px] w-[42px] place-items-center rounded-[14px] border border-white/[0.06] bg-white/[0.12] text-white/90 transition-[background-color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.18] enabled:active:scale-[0.96]"
  >
    {children}
  </button>
)

const RoundQuick: React.FC<{ label: string; onClick: () => void; children: React.ReactNode }> = ({ label, onClick, children }) => (
  <button
    type="button"
    aria-label={label}
    onClick={onClick}
    className="grid h-11 w-11 place-items-center rounded-full border border-white/[0.06] bg-white/[0.12] text-white/90 transition-[background-color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.18] enabled:active:scale-[0.96]"
  >
    {children}
  </button>
)

function useMenuClock() {
  const [now, setNow] = useState(() => new Date())
  useEffect(() => {
    const t = window.setInterval(() => setNow(new Date()), 30_000)
    return () => window.clearInterval(t)
  }, [])
  return useMemo(
    () =>
      now.toLocaleString(undefined, {
        weekday: 'short',
        month: 'short',
        day: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
      }),
    [now],
  )
}

/** macOS menu-bar cluster: battery, Wi‑Fi, Control Center, Focus, clock. */
export const MacMenuBarStrip: React.FC<{
  open: boolean
  triggerRef: React.RefObject<HTMLButtonElement | null>
  battery?: BatteryState
  privacy: PrivacyState
  /** Hide clock / trim width when inset for browser window controls. */
  compact?: boolean
  onToggleControlCenter: () => void
  onFocus: () => void
}> = ({ open, triggerRef, battery, privacy, compact = false, onToggleControlCenter, onFocus }) => {
  const clock = useMenuClock()
  const wifiOn = Boolean(privacy.wifi?.name?.trim())
  const sensitive = privacy.mic || privacy.camera

  return (
    <div
      data-notch-part
      className="flex h-[22px] max-w-[min(100vw-24px,520px)] items-center gap-0.5 rounded-md px-1 text-white/90"
    >
      {battery?.supported && !compact && (
        <span className="hidden items-center gap-1 px-1.5 text-[11px] font-medium tabular-nums sm:flex" aria-label="Battery">
          <span className="opacity-90">{Math.round(battery.level * 100)}%</span>
        </span>
      )}
      <button
        type="button"
        data-notch-part
        aria-label="Wi‑Fi"
        onClick={() => void window.bridge?.invoke('system:control', 'wifi')}
        className={`grid h-[22px] w-[22px] place-items-center rounded-md transition-[background-color,color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/10 enabled:active:scale-[0.96] ${wifiOn ? 'text-white' : 'text-white/45'}`}
      >
        <Wifi size={13} strokeWidth={2.2} />
      </button>
      <motion.button
        ref={triggerRef}
        type="button"
        data-notch-part
        aria-label="Control Center"
        aria-expanded={open}
        whileTap={{ scale: 0.96 }}
        transition={press}
        onClick={onToggleControlCenter}
        className={`grid h-[22px] min-w-[22px] place-items-center rounded-md px-1 outline-none transition-[background-color,box-shadow,transform] duration-150 ease-out focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] ${
          open ? 'bg-white/22 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.25)]' : '[@media(hover:hover)]:hover:bg-white/10'
        }`}
      >
        <ControlCenterIcon size={12} />
      </motion.button>
      <button
        type="button"
        data-notch-part
        aria-label="Focus assist"
        onClick={onFocus}
        className="grid h-[22px] w-[22px] place-items-center rounded-md text-white/75 transition-[background-color,color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/10 enabled:active:scale-[0.96]"
      >
        <Moon size={12} strokeWidth={2.2} />
      </button>
      {!compact && (
        <span className="hidden px-1.5 text-[11px] font-medium tracking-tight text-white/85 lg:inline" aria-hidden>
          {clock}
        </span>
      )}
      {sensitive && (
        <span
          className="ml-0.5 h-2 w-2 shrink-0 rounded-full bg-[#34c759] shadow-[0_0_6px_rgba(52,199,89,0.8)]"
          aria-label={privacy.camera ? 'Camera in use' : 'Microphone in use'}
        />
      )}
    </div>
  )
}

/** @deprecated Use MacMenuBarStrip — kept for imports that expect the old name. */
export const MacControlCenterTrigger = MacMenuBarStrip

export const MacControlCenterSurface: React.FC<MacControlCenterProps> = ({
  open,
  onClose,
  onOpenSettings,
  privacy,
  nowPlaying,
  triggerRef,
}) => {
  const calm = useReducedMotion()
  const anchorRect = useAnchorRect(open, triggerRef)
  const [volume, setVolume] = useState<VolumeState | null>(null)
  const [brightness, setBrightness] = useState<number | null>(null)
  const [volDrag, setVolDrag] = useState<number | null>(null)
  const [brightDrag, setBrightDrag] = useState<number | null>(null)

  const volLevel = volDrag ?? volume?.level ?? 0
  const brightLevel = brightDrag ?? brightness ?? 0
  const wifiOn = Boolean(privacy.wifi?.name?.trim())
  const btOn = privacy.bluetooth.length > 0

  useEffect(() => {
    if (!open) return
    let live = true
    const read = async () => {
      const [vol, bright] = await Promise.all([
        window.bridge?.invoke<VolumeState | null>('volume:get').catch(() => null),
        window.bridge?.invoke<number | null>('brightness:get').catch(() => null),
      ])
      if (!live) return
      if (vol) setVolume(vol)
      setBrightness(typeof bright === 'number' ? bright : null)
    }
    void read()
    return () => {
      live = false
    }
  }, [open])

  const control = (id: string) => () => void window.bridge?.invoke('system:control', id)
  const mediaKey = (key: 'play-pause' | 'next' | 'previous') => () => void window.bridge?.invoke('media:key', key)

  const toggleMute = () => {
    void window.bridge?.invoke<VolumeState | null>('volume:mute', !volume?.muted).then((next) => {
      if (next) setVolume(next)
    })
  }

  const mediaTitle = nowPlaying?.title ? simpleMediaTitle(nowPlaying.title, nowPlaying.artist) : null
  const mediaSubtitle = nowPlaying?.artist?.trim() || ''
  const privacyChip =
    privacy.camera && privacy.micApps.length
      ? `${privacy.cameraApps[0] ?? 'App'} recently`
      : privacy.mic && privacy.micApps.length
        ? `${privacy.micApps[0] ?? 'App'} recently`
        : privacy.camera
          ? 'Camera in use'
          : privacy.mic
            ? 'Microphone in use'
            : null

  const volLeft =
    volume?.muted || volLevel === 0 ? (
      <VolumeX size={14} strokeWidth={2} />
    ) : volLevel < 0.35 ? (
      <Volume1 size={14} strokeWidth={2} />
    ) : (
      <Volume2 size={14} strokeWidth={2} />
    )

  const itemMotion = (index: number) =>
    calm
      ? {}
      : {
          initial: { opacity: 0, y: 6 },
          animate: { opacity: 1, y: 0 },
          transition: { ...contentReveal, delay: staggerDelay(index, 0.028) },
        }

  return (
    <NotchAnchoredPanel
      open={open}
      onClose={onClose}
      anchorRect={anchorRect}
      dockSide="bottom"
      width={340}
      variant="controlCenter"
      label="Control Center"
    >
      <div className="min-h-0 flex-1 overflow-y-auto p-2.5 [scrollbar-width:thin]">
        <AnimatePresence>
          {open && (
            <motion.div key="cc-grid" initial={{ opacity: calm ? 1 : 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0, transition: ccExit }}>
              {privacyChip && (
                <motion.div {...itemMotion(0)} className="mb-2 flex justify-center">
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-white/[0.1] bg-white/[0.14] px-2.5 py-1 text-[10px] font-semibold text-white/90">
                    <span className="h-1.5 w-1.5 rounded-full bg-[#34c759]" />
                    {privacyChip}
                  </span>
                </motion.div>
              )}

              <div className="grid grid-cols-2 gap-2">
                <motion.div {...itemMotion(1)} className="flex flex-col gap-2">
                  <StackConnect
                    label="Wi‑Fi"
                    detail={privacy.wifi?.name?.trim() || 'Not connected'}
                    active={wifiOn}
                    icon={<Wifi size={14} strokeWidth={2.4} />}
                    onClick={control('wifi')}
                  />
                  <StackConnect
                    label="Bluetooth"
                    detail={btOn ? 'On' : 'Off'}
                    active={btOn}
                    icon={<Bluetooth size={14} strokeWidth={2.4} />}
                    onClick={control('bluetooth')}
                  />
                  <StackConnect
                    label="Nearby sharing"
                    detail="Everyone"
                    active={false}
                    icon={<Radio size={14} strokeWidth={2.4} />}
                    onClick={control('nearby')}
                  />
                </motion.div>

                <motion.div {...itemMotion(2)} className="row-span-3">
                  <Tile className="flex h-full min-h-[168px] flex-col p-2.5">
                    <div className="relative min-h-0 flex-1">
                      {nowPlaying?.thumbnailUrl ? (
                        <img
                          src={nowPlaying.thumbnailUrl}
                          alt=""
                          className="absolute right-0 top-0 h-11 w-11 rounded-md object-cover shadow-md"
                        />
                      ) : null}
                      <p className="pr-12 text-[13px] font-semibold leading-snug text-white">{mediaTitle ?? 'Not Playing'}</p>
                      {mediaTitle && mediaSubtitle ? (
                        <p className="mt-0.5 line-clamp-2 pr-2 text-[10px] leading-snug text-white/50">{mediaSubtitle}</p>
                      ) : null}
                    </div>
                    <div className="mt-2 flex items-center justify-center gap-5">
                      <button type="button" aria-label="Previous track" onClick={mediaKey('previous')} className="text-white/65 transition-[color,transform] duration-150 ease-out [@media(hover:hover)]:hover:text-white enabled:active:scale-[0.96]">
                        <SkipBack size={17} fill="currentColor" />
                      </button>
                      <button
                        type="button"
                        aria-label={nowPlaying?.isPlaying ? 'Pause' : 'Play'}
                        onClick={mediaKey('play-pause')}
                        className="grid h-8 w-8 place-items-center rounded-full bg-white/18 text-white transition-[transform,background-color] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/25 enabled:active:scale-[0.96]"
                      >
                        {nowPlaying?.isPlaying ? <Pause size={15} fill="currentColor" /> : <Play size={15} fill="currentColor" className="ml-0.5" />}
                      </button>
                      <button type="button" aria-label="Next track" onClick={mediaKey('next')} className="text-white/65 transition-[color,transform] duration-150 ease-out [@media(hover:hover)]:hover:text-white enabled:active:scale-[0.96]">
                        <SkipForward size={17} fill="currentColor" />
                      </button>
                    </div>
                  </Tile>
                </motion.div>

                <motion.div {...itemMotion(3)} className="col-span-2 grid grid-cols-[1fr_auto_auto] gap-2">
                  <button
                    type="button"
                    onClick={control('focus')}
                    className="flex min-h-[42px] items-center gap-2 rounded-[14px] border border-white/[0.06] bg-white/[0.12] px-3 text-left transition-[background-color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.16] enabled:active:scale-[0.96]"
                  >
                    <Moon size={16} className="text-white/85" />
                    <span className="text-[13px] font-semibold text-white">Focus</span>
                  </button>
                  <MiniSquare label="Multitasking settings" onClick={control('display')}>
                    <LayoutGrid size={17} strokeWidth={2} />
                  </MiniSquare>
                  <MiniSquare label="Display settings" onClick={control('display')}>
                    <MonitorUp size={17} strokeWidth={2} />
                  </MiniSquare>
                </motion.div>

                <motion.div {...itemMotion(4)} className="col-span-2">
                  <Tile className="px-2.5 py-2">
                    <p className="mb-1.5 text-[11px] font-semibold text-white/75">Display</p>
                    <div className="flex items-center gap-2">
                      <Sun size={14} className="shrink-0 text-white/55" />
                      <AppleSlider
                        value={brightLevel}
                        disabled={brightness == null}
                        ariaLabel="Brightness"
                        onChange={(v) => setBrightDrag(v)}
                        onCommit={(v) => {
                          void window.bridge?.invoke('brightness:set', v).then((next) => {
                            if (typeof next === 'number') setBrightness(next)
                            setBrightDrag(null)
                          })
                        }}
                      />
                      <Sun size={18} className="shrink-0 text-white/55" />
                    </div>
                  </Tile>
                </motion.div>

                <motion.div {...itemMotion(5)} className="col-span-2">
                  <Tile className="px-2.5 py-2">
                    <p className="mb-1.5 text-[11px] font-semibold text-white/75">Sound</p>
                    <div className="flex items-center gap-2">
                      <button type="button" aria-label={volume?.muted ? 'Unmute' : 'Mute'} onClick={toggleMute} className="shrink-0 text-white/55 transition-colors hover:text-white">
                        {volLeft}
                      </button>
                      <AppleSlider
                        value={volLevel}
                        disabled={!volume}
                        ariaLabel="Volume"
                        onChange={(v) => setVolDrag(v)}
                        onCommit={(v) => {
                          void window.bridge?.invoke('volume:set', v).then((next) => {
                            if (next) setVolume(next as VolumeState)
                            setVolDrag(null)
                          })
                        }}
                      />
                      <Volume2 size={16} className="shrink-0 text-white/45" aria-hidden />
                    </div>
                  </Tile>
                </motion.div>

                <motion.div {...itemMotion(6)} className="col-span-2 flex items-center justify-center gap-3 pt-0.5 pb-1">
                  <RoundQuick label="Calculator" onClick={control('calculator')}>
                    <Calculator size={18} strokeWidth={2} />
                  </RoundQuick>
                  <RoundQuick label="Timer" onClick={control('timer')}>
                    <Timer size={18} strokeWidth={2} />
                  </RoundQuick>
                  <RoundQuick label="Lock PC" onClick={control('lock')}>
                    <Lock size={18} strokeWidth={2} />
                  </RoundQuick>
                  <RoundQuick
                    label="Blobi settings"
                    onClick={() => {
                      onClose()
                      onOpenSettings()
                    }}
                  >
                    <Settings size={18} strokeWidth={2} />
                  </RoundQuick>
                </motion.div>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </NotchAnchoredPanel>
  )
}
