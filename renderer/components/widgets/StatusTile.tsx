import React from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { BatteryCharging, BatteryFull, BatteryLow, BatteryMedium, Camera, Mic } from 'lucide-react'
import { Tile, TileLabel } from '../ui/tile'
import { CAMERA, LOW, LOW_LEVEL, MIC } from '../notch/CollapsedStatus'
import type { PrivacyState } from '../../hooks/usePrivacy'
import type { BatteryState } from '../../hooks/useBattery'
import { useUsage } from '../../hooks/useUsage'
import { ScrollingText } from '../notch/ScrollingText'

export const STATUS_WIDTH = 186

/** The card's two faces: what is happening, and how hard the machine is working. */
export type StatusPage = 'now' | 'usage'

const spring = { type: 'spring' as const, stiffness: 420, damping: 32 }

/** Charging is the system green; a battery that is simply fine stays white. */
const CHARGING = '#30D158'
const PLAIN = 'rgba(255, 255, 255, 0.85)'

/** Always show battery whenever supported on the machine (even at 100% full or charging). */
export const batteryShown = (battery: BatteryState) => battery.supported

/** The Status tile is active whenever the setting is enabled. */
export const statusShown = (_privacy: PrivacyState, _battery: BatteryState) => true

/** Check if there are active "Right now" items (Mic, Camera, or Battery). */
export const hasRightNowContent = (privacy: PrivacyState, battery: BatteryState) =>
  privacy.micApps.length > 0 || privacy.cameraApps.length > 0 || batteryShown(battery)

/** Row component for Right Now items with ScrollingText for overflowing app names */
const Row: React.FC<{ icon: React.ReactNode; color: string; name: string; note: string }> = ({ icon, color, name, note }) => (
  <motion.div
    layout
    initial={{ opacity: 0, scale: 0.95, y: 4 }}
    animate={{ opacity: 1, scale: 1, y: 0 }}
    exit={{ opacity: 0, scale: 0.9, x: 8 }}
    transition={spring}
    className="flex h-[28px] min-w-0 items-center gap-2 px-0.5"
  >
    <span
      className="grid h-[22px] w-[22px] shrink-0 place-items-center transition-transform"
      style={{ color }}
    >
      {icon}
    </span>
    <ScrollingText className="min-w-0 flex-1 text-[12px] font-medium leading-none text-white/90">
      {name}
    </ScrollingText>
    <span className="shrink-0 text-[11px] text-white/50">{note}</span>
  </motion.div>
)

/** The three readings, outermost ring first, as concentric rings in system colours. */
const READINGS = [
  { key: 'cpu', label: 'CPU', color: '#3B82F6' },
  { key: 'gpu', label: 'GPU', color: '#22C55E' },
  { key: 'memory', label: 'Memory', color: '#F97316' },
] as const

const RINGS = 64
const STROKE = 5
const radius = (index: number) => RINGS / 2 - STROKE / 2 - index * (STROKE + 2.5)

const Ring: React.FC<{ r: number; share: number | null; color: string }> = ({ r, share, color }) => {
  const length = 2 * Math.PI * r
  return (
    <>
      <circle cx={RINGS / 2} cy={RINGS / 2} r={r} fill="none" stroke="rgba(255,255,255,0.06)" strokeWidth={STROKE} />
      <motion.circle
        cx={RINGS / 2}
        cy={RINGS / 2}
        r={r}
        fill="none"
        stroke={color}
        strokeWidth={STROKE}
        strokeLinecap="round"
        strokeDasharray={length}
        initial={false}
        animate={{
          strokeDashoffset: length * (1 - Math.min(1, Math.max(0, share ?? 0))),
          opacity: share == null ? 0.3 : 1,
        }}
        transition={spring}
      />
    </>
  )
}

const percent = (share: number | null) => (share == null ? '—' : `${Math.round(share * 100)}%`)

/** Usage Page (CPU, GPU, Memory metrics) */
const UsagePage: React.FC = () => {
  const usage = useUsage(true)
  const shares: Record<(typeof READINGS)[number]['key'], number | null> = {
    cpu: usage?.cpu ?? null,
    gpu: usage?.gpu == null ? null : usage.gpu / 100,
    memory: usage?.memory ?? null,
  }

  return (
    <div className="flex h-full items-center gap-2.5 px-0.5 pt-0.5">
      <div className="relative grid place-items-center shrink-0">
        <svg viewBox={`0 0 ${RINGS} ${RINGS}`} width={RINGS} height={RINGS} className="-rotate-90">
          {READINGS.map((reading, index) => (
            <Ring key={reading.key} r={radius(index)} share={shares[reading.key]} color={reading.color} />
          ))}
        </svg>
      </div>
      <div className="flex min-w-0 flex-1 flex-col gap-[6px]">
        {READINGS.map((reading) => (
          <div key={reading.key} className="flex items-center gap-1.5">
            <span className="h-[6px] w-[6px] shrink-0 rounded-full" style={{ background: reading.color }} />
            <span className="min-w-0 flex-1 truncate text-[11px] font-medium leading-none text-white/55">
              {reading.label}
            </span>
            <span
              className="shrink-0 text-[11px] font-semibold tabular-nums leading-none"
              style={{ color: shares[reading.key] == null ? 'rgba(255,255,255,0.3)' : reading.color }}
            >
              {percent(shares[reading.key])}
            </span>
          </div>
        ))}
      </div>
    </div>
  )
}

/** Right Now Page (Mic, Camera, Battery status) */
const NowPage: React.FC<{ privacy: PrivacyState; battery: BatteryState }> = ({ privacy, battery }) => {
  const low = !battery.charging && battery.level <= LOW_LEVEL
  const BatteryIcon = battery.charging ? BatteryCharging : low ? BatteryLow : battery.level < 0.6 ? BatteryMedium : BatteryFull

  return (
    <div className="flex flex-col gap-1.5 pt-0.5">
      <AnimatePresence initial={false}>
        {privacy.micApps.length > 0 && (
          <Row key="mic" icon={<Mic size={15} strokeWidth={2.2} />} color={MIC} name={privacy.micApps.join(', ')} note="Mic" />
        )}
        {privacy.cameraApps.length > 0 && (
          <Row key="camera" icon={<Camera size={15} strokeWidth={2.2} />} color={CAMERA} name={privacy.cameraApps.join(', ')} note="Camera" />
        )}
        {batteryShown(battery) && (
          <Row
            key="battery"
            icon={<BatteryIcon size={15} strokeWidth={2.2} />}
            color={battery.charging ? CHARGING : low ? LOW : PLAIN}
            name={`${Math.round(battery.level * 100)}%`}
            note={battery.charging ? 'Charging' : low ? 'Low' : 'Battery'}
          />
        )}
      </AnimatePresence>
    </div>
  )
}

/** What is happening right now, and how hard the machine is working. */
export const StatusTile: React.FC<{
  privacy: PrivacyState
  battery: BatteryState
  page: StatusPage
  onPage: (page: StatusPage) => void
}> = ({ privacy, battery, page, onPage }) => {
  const hasNowContent = hasRightNowContent(privacy, battery)
  // Fallback to Usage if no active Right Now items exist
  const activeFace = hasNowContent ? page : 'usage'
  const dir = activeFace === 'usage' ? 1 : -1

  return (
    <Tile width={STATUS_WIDTH}>
      <div className="flex h-full flex-col justify-between">
        {/* Sleek Segmented Header Bar */}
        <div className="flex items-center justify-between gap-1 pb-1">
          {hasNowContent ? (
            <div className="flex w-full rounded-[8px] bg-white/[0.08] p-[2px]">
              {(['now', 'usage'] as const).map((face) => (
                <button
                  key={face}
                  type="button"
                  aria-pressed={activeFace === face}
                  onClick={(e) => {
                    e.stopPropagation()
                    onPage(face)
                  }}
                  className={`relative z-10 h-[18px] flex-1 text-[11px] font-medium transition-colors ${activeFace === face ? 'text-white' : 'text-white/50 hover:text-white/75'}`}
                >
                  {activeFace === face && (
                    <motion.div
                      layoutId="status-tab"
                      className="absolute inset-0 z-[-1] rounded-[6px] bg-[#636366] shadow-[0_1px_3px_rgba(0,0,0,0.35)]"
                      transition={spring}
                    />
                  )}
                  {face === 'now' ? 'Active' : 'Usage'}
                </button>
              ))}
            </div>
          ) : (
            <TileLabel className="px-0.5">System usage</TileLabel>
          )}
        </div>

        {/* Content Area */}
        <div className="min-h-0 flex-1 overflow-hidden pt-0.5">
          <AnimatePresence mode="wait" initial={false}>
            <motion.div
              key={activeFace}
              className="h-full"
              initial={{ opacity: 0, x: 14 * dir }}
              animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, x: -14 * dir }}
              transition={{ duration: 0.16 }}
            >
              {activeFace === 'now' ? <NowPage privacy={privacy} battery={battery} /> : <UsagePage />}
            </motion.div>
          </AnimatePresence>
        </div>
      </div>
    </Tile>
  )
}
