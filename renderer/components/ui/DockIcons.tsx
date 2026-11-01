import React from 'react'

/**
 * The dock's glyphs, drawn in the manner of SF Symbols: one weight, round caps
 * and joins, and a filled form for the selected state (HIG: "prefer filled
 * symbols" for the chosen item). The filled form shows when the button around
 * it is aria-pressed, so a glyph needs no state of its own.
 */
const Glyph: React.FC<{ size?: number; solid?: boolean; outline: React.ReactNode; filled: React.ReactNode }> = ({ size = 14, solid, outline, filled }) => (
  <>
    {!solid && (
      <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden className="group-aria-pressed/rail:hidden">
        {outline}
      </svg>
    )}
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="currentColor"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
      className={solid ? undefined : 'hidden group-aria-pressed/rail:block'}
    >
      {filled}
    </svg>
  </>
)

/** Cut-outs inside a filled shape are drawn in the selected circle's own white. */
const CUT = { stroke: 'var(--cut, #fff)', fill: 'none' } as const

const HOUSE = 'M4 11.1 11.2 4.6a1.2 1.2 0 0 1 1.6 0L20 11.1V19a1.6 1.6 0 0 1-1.6 1.6h-3.1v-5.4a.6.6 0 0 0-.6-.6H9.3a.6.6 0 0 0-.6.6v5.4H5.6A1.6 1.6 0 0 1 4 19z'

export const HomeIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => <Glyph solid={solid} size={size} outline={<path d={HOUSE} />} filled={<path d={HOUSE} />} />

const TILES = [
  [4, 4],
  [13.5, 4],
  [4, 13.5],
  [13.5, 13.5],
] as const

export const WidgetsIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph solid={solid}
    size={size}
    outline={TILES.map(([x, y]) => <rect key={`${x}${y}`} x={x} y={y} width={6.5} height={6.5} rx={1.8} />)}
    filled={TILES.map(([x, y]) => <rect key={`${x}${y}`} x={x} y={y} width={6.5} height={6.5} rx={1.8} />)}
  />
)

export const TasksIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph solid={solid}
    size={size}
    outline={
      <>
        <circle cx={12} cy={12} r={8.4} />
        <path d="m8.4 12.3 2.5 2.5 4.8-5.2" />
      </>
    }
    filled={
      <>
        <circle cx={12} cy={12} r={8.4} />
        <path d="m8.4 12.3 2.5 2.5 4.8-5.2" {...CUT} />
      </>
    }
  />
)

const FOLDER = 'M3.6 7.4a2 2 0 0 1 2-2h3.3l2 2.2h7.5a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2H5.6a2 2 0 0 1-2-2z'

export const FilesIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => <Glyph solid={solid} size={size} outline={<path d={FOLDER} />} filled={<path d={FOLDER} />} />

/** A gear: a ring of eight teeth around a hub. */
const TEETH = Array.from({ length: 8 }, (_, i) => i * 45)
const gearTeeth = TEETH.map((deg) => <rect key={deg} x={10.4} y={2.6} width={3.2} height={4.2} rx={1.1} transform={`rotate(${deg} 12 12)`} />)

export const SettingsIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph solid={solid}
    size={size}
    outline={
      <>
        <circle cx={12} cy={12} r={5.6} />
        <circle cx={12} cy={12} r={2.1} />
        {gearTeeth}
      </>
    }
    filled={
      <>
        <circle cx={12} cy={12} r={6.2} />
        {gearTeeth}
        <circle cx={12} cy={12} r={2.2} {...CUT} />
      </>
    }
  />
)

export const PencilIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph solid={solid}
    size={size}
    outline={<path d="m5 19 .9-3.9L16.6 4.4a1.9 1.9 0 0 1 2.7 0l.3.3a1.9 1.9 0 0 1 0 2.7L8.9 18.1zM14.6 6.4l3 3" />}
    filled={
      <>
        <path d="m5 19 .9-3.9L16.6 4.4a1.9 1.9 0 0 1 2.7 0l.3.3a1.9 1.9 0 0 1 0 2.7L8.9 18.1z" />
        <path d="m14.6 6.4 3 3" {...CUT} />
      </>
    }
  />
)

export const CheckIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph solid={solid} size={size} outline={<path d="m5.5 12.8 4.3 4.3 8.7-9.6" strokeWidth={2.3} />} filled={<path d="m5.5 12.8 4.3 4.3 8.7-9.6" strokeWidth={2.3} />} />
)

const SHACKLE_CLOSED = 'M8 10.6V8a4 4 0 0 1 8 0v2.6'
const SHACKLE_OPEN = 'M8 10.6V8a4 4 0 0 1 7.6-1.7'

export const LockIcon: React.FC<{ size?: number; open?: boolean; solid?: boolean }> = ({ size, open, solid }) => {
  const shackle = open ? SHACKLE_OPEN : SHACKLE_CLOSED
  return (
    <Glyph solid={solid}
      size={size}
      outline={
        <>
          <rect x={5} y={10.6} width={14} height={9.8} rx={2.4} />
          <path d={shackle} />
        </>
      }
      filled={
        <>
          <rect x={5} y={10.6} width={14} height={9.8} rx={2.4} />
          <path d={shackle} fill="none" />
        </>
      }
    />
  )
}

export const PowerIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph solid={solid}
    size={size}
    outline={
      <>
        <path d="M12 3.6v7.6" />
        <path d="M7.2 6.9a7.6 7.6 0 1 0 9.6 0" />
      </>
    }
    filled={
      <>
        <path d="M12 3.6v7.6" />
        <path d="M7.2 6.9a7.6 7.6 0 1 0 9.6 0" />
      </>
    }
  />
)

export const CompanionIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph
    solid={solid}
    size={size}
    outline={
      <>
        <rect x={4.5} y={6.5} width={15} height={12.5} rx={4} />
        <path d="M12 6.5V3.8" />
        <path d="M9.2 12v1.2M14.8 12v1.2" />
      </>
    }
    filled={
      <>
        <rect x={4.5} y={6.5} width={15} height={12.5} rx={4} />
        <path d="M12 6.5V3.8" fill="none" />
        <path d="M9.2 12v1.2M14.8 12v1.2" {...CUT} strokeWidth={2.2} />
      </>
    }
  />
)

/** Appearance: a disc, half of it filled. */
export const LookIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph
    solid={solid}
    size={size}
    outline={
      <>
        <circle cx={12} cy={12} r={8.2} />
        <path d="M12 3.8v16.4a8.2 8.2 0 0 0 0-16.4z" fill="currentColor" />
      </>
    }
    filled={
      <>
        <circle cx={12} cy={12} r={8.2} />
        <path d="M12 3.8v16.4a8.2 8.2 0 0 1 0-16.4z" fill="none" stroke="none" />
        <path d="M12 6.4v11.2a5.6 5.6 0 0 1 0-11.2z" stroke="none" fill="var(--cut, #fff)" />
      </>
    }
  />
)

export const HourglassIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => (
  <Glyph
    solid={solid}
    size={size}
    outline={
      <>
        <path d="M7.4 4h9.2M7.4 20h9.2" />
        <path d="M8.2 4c0 4 2.2 5.4 3.8 8-1.6 2.6-3.8 4-3.8 8M15.8 4c0 4-2.2 5.4-3.8 8 1.6 2.6 3.8 4 3.8 8" />
      </>
    }
    filled={
      <>
        <path d="M7.4 4h9.2M7.4 20h9.2" />
        <path d="M8.2 4c0 4 2.2 5.4 3.8 8-1.6 2.6-3.8 4-3.8 8h7.6c0-4-2.2-5.4-3.8-8 1.6-2.6 3.8-4 3.8-8z" />
      </>
    }
  />
)

const HEART = 'M12 19.6s-7.2-4.4-7.2-9.7A4.1 4.1 0 0 1 12 7.4a4.1 4.1 0 0 1 7.2 2.5c0 5.3-7.2 9.7-7.2 9.7z'
export const HeartIcon: React.FC<{ size?: number; solid?: boolean }> = ({ size, solid }) => <Glyph solid={solid} size={size} outline={<path d={HEART} />} filled={<path d={HEART} />} />
