import React, { useCallback, useEffect, useRef, useState } from 'react'
import { AnimatePresence, motion, useAnimationControls, useMotionValue, useReducedMotion, useSpring } from 'motion/react'
import type { PalType } from '../../lib/pals'

export type PalState = 'default' | 'working' | 'sleeping'

type Reaction = 'hop' | 'wiggle' | 'spin' | 'squish'
type Mood = 'calm' | 'love' | 'dizzy'

const INK = '#2B2530'
/** SVG groups that scale or turn about their own box, not the corner of the picture. */
const own = (origin = '50% 100%') => ({ transformBox: 'fill-box' as const, transformOrigin: origin })

/**
 * A pal's life, shared by all of them: it blinks now and then, its eyes follow the pointer, a
 * poke makes it react (a hop, a wiggle, a spin, a squish), three quick pokes make it fall in
 * love, and six make it dizzy. Asleep it only breathes; working, it hunches and focuses.
 */
function usePalLife(type: PalType, state: PalState, interactive: boolean, paused: boolean) {
  const calm = useReducedMotion()
  const body = useAnimationControls()
  const [blink, setBlink] = useState(false)
  const [mood, setMood] = useState<Mood>('calm')
  const [hearts, setHearts] = useState(0)
  const [pokes, setPokes] = useState(0)
  const taps = useRef<number[]>([])
  const lookX = useSpring(useMotionValue(0), { stiffness: 140, damping: 18 })
  const lookY = useSpring(useMotionValue(0), { stiffness: 140, damping: 18 })
  const still = paused || !!calm

  // Blinks, at irregular gaps.
  useEffect(() => {
    if (still || state === 'sleeping') return
    let timer: ReturnType<typeof setTimeout>
    const next = () => {
      timer = setTimeout(() => {
        setBlink(true)
        timer = setTimeout(() => {
          setBlink(false)
          next()
        }, 130)
      }, 2200 + Math.random() * 3400)
    }
    next()
    return () => clearTimeout(timer)
  }, [still, state])

  // The eyes follow the pointer, a little: toward it, never far.
  useEffect(() => {
    if (!interactive || still || state === 'sleeping') {
      lookX.set(0)
      lookY.set(0)
      return
    }
    const move = (event: PointerEvent) => {
      lookX.set(Math.max(-1, Math.min(1, (event.clientX - window.innerWidth / 2) / 400)))
      lookY.set(Math.max(-1, Math.min(1, (event.clientY - 60) / 160)))
    }
    window.addEventListener('pointermove', move)
    return () => window.removeEventListener('pointermove', move)
  }, [interactive, still, state, lookX, lookY])

  const react = useCallback(
    (reaction: Reaction) => {
      if (reaction === 'hop') return body.start({ y: [0, -22, 0, -7, 0], scaleY: [1, 1.08, 0.86, 1.03, 1], scaleX: [1, 0.94, 1.1, 0.99, 1], transition: { duration: 0.7, times: [0, 0.35, 0.6, 0.8, 1], ease: 'easeOut' } })
      if (reaction === 'wiggle') return body.start({ rotate: [0, -9, 9, -6, 6, 0], transition: { duration: 0.6, ease: 'easeInOut' } })
      if (reaction === 'spin') return body.start({ rotate: [0, 360], y: [0, -14, 0], transition: { duration: 0.7, ease: 'easeInOut' } })
      return body.start({ scaleX: [1, 1.22, 0.94, 1.04, 1], scaleY: [1, 0.78, 1.08, 0.98, 1], transition: { duration: 0.55, ease: 'easeOut' } })
    },
    [body],
  )

  // Now and then, with nobody poking it, a pal does its own little thing.
  useEffect(() => {
    if (still || state !== 'default') return
    const own: Record<PalType, Reaction> = { mochi: 'squish', bun: 'hop', pip: 'hop', toasty: 'wiggle', jelly: 'squish', cloudy: 'wiggle', boba: 'wiggle', pengu: 'hop', waffle: 'squish' }
    const timer = setInterval(() => void react(own[type]), 7000 + Math.random() * 5000)
    return () => clearInterval(timer)
  }, [type, still, state, react])

  const poke = useCallback(() => {
    if (state === 'sleeping') return void react('squish')
    const now = Date.now()
    taps.current = [...taps.current.filter((t) => now - t < 4000), now]
    const recent = taps.current.filter((t) => now - t < 2000).length
    setPokes((n) => n + 1)
    if (taps.current.length >= 6) {
      taps.current = []
      setMood('dizzy')
      void body.start({ rotate: [0, -14, 14, -10, 10, -4, 4, 0], transition: { duration: 1.3, ease: 'easeInOut' } })
      setTimeout(() => setMood('calm'), 1500)
    } else if (recent >= 3) {
      setMood('love')
      setHearts((n) => n + 1)
      void react('hop')
      setTimeout(() => setMood('calm'), 1600)
    } else {
      const set: Reaction[] = ['hop', 'wiggle', 'spin', 'squish']
      void react(set[(Math.random() * set.length) | 0])
    }
  }, [state, react, body])

  return { body, blink, mood, hearts, pokes, lookX, lookY, poke, still }
}

/** The eyes: open, shut asleep, a smile when in love, crossed when dizzy; they look where the pointer is. */
const Eyes: React.FC<{ y: number; gap: number; r: number; blink: boolean; state: PalState; mood: Mood; look: { x: number; y: number }; ink?: string }> = ({ y, gap, r, blink, state, mood, look, ink = INK }) => {
  const xs = [50 - gap, 50 + gap]
  if (state === 'sleeping')
    return (
      <g stroke={ink} strokeWidth={2.4} strokeLinecap="round" fill="none">
        {xs.map((x) => (
          <path key={x} d={`M${x - r} ${y} Q${x} ${y + r * 1.3} ${x + r} ${y}`} />
        ))}
      </g>
    )
  if (mood === 'love')
    return (
      <g stroke={ink} strokeWidth={2.6} strokeLinecap="round" fill="none">
        {xs.map((x) => (
          <path key={x} d={`M${x - r} ${y + r * 0.5} Q${x} ${y - r * 1.2} ${x + r} ${y + r * 0.5}`} />
        ))}
      </g>
    )
  if (mood === 'dizzy')
    return (
      <g stroke={ink} strokeWidth={2.4} strokeLinecap="round">
        {xs.map((x) => (
          <g key={x}>
            <path d={`M${x - r * 0.8} ${y - r * 0.8} L${x + r * 0.8} ${y + r * 0.8}`} />
            <path d={`M${x + r * 0.8} ${y - r * 0.8} L${x - r * 0.8} ${y + r * 0.8}`} />
          </g>
        ))}
      </g>
    )
  const squint = state === 'working'
  return (
    <g transform={`translate(${look.x * 2.2} ${look.y * 1.6 + (squint ? 1.5 : 0)})`}>
      {xs.map((x) => (
        <g key={x}>
          <ellipse cx={x} cy={y} rx={r} ry={blink ? 0.7 : squint ? r * 0.8 : r * 1.15} fill={ink} />
          {!blink && <circle cx={x + r * 0.32} cy={y - r * 0.4} r={r * 0.34} fill="#fff" />}
        </g>
      ))}
    </g>
  )
}

const Cheeks: React.FC<{ y: number; gap: number; color?: string; strong?: boolean }> = ({ y, gap, color = '#F59CB4', strong }) => (
  <g fill={color} opacity={strong ? 0.85 : 0.55}>
    <ellipse cx={50 - gap} cy={y} rx={5} ry={3.2} />
    <ellipse cx={50 + gap} cy={y} rx={5} ry={3.2} />
  </g>
)

/** A smile that opens when something good happens, and an "o" when dizzy. */
const Mouth: React.FC<{ y: number; mood: Mood; state: PalState; ink?: string }> = ({ y, mood, state, ink = INK }) => {
  if (mood === 'dizzy') return <ellipse cx={50} cy={y + 1} rx={2.6} ry={3} fill={ink} />
  if (mood === 'love') return <path d={`M44 ${y - 1} Q50 ${y + 8} 56 ${y - 1} Z`} fill={ink} />
  if (state === 'sleeping') return <ellipse cx={50} cy={y + 1} rx={1.8} ry={1.4} fill={ink} opacity={0.7} />
  return <path d={`M45.5 ${y} Q48 ${y + 3.2} 50 ${y} Q52 ${y + 3.2} 54.5 ${y}`} stroke={ink} strokeWidth={1.9} strokeLinecap="round" fill="none" />
}

const Heart: React.FC<{ x: number; delay: number; color: string }> = ({ x, delay, color }) => (
  <motion.path
    d="M0 3 C0 -1.5 6 -1.5 6 3 C6 6.5 0 10 0 10 C0 10 -6 6.5 -6 3 C-6 -1.5 0 -1.5 0 3 Z"
    fill={color}
    initial={{ opacity: 0, x, y: 28, scale: 0.4 }}
    animate={{ opacity: [0, 1, 1, 0], x: x + (x > 50 ? 6 : -6), y: -6, scale: [0.4, 1, 1.1, 0.9] }}
    transition={{ duration: 1.3, delay, ease: 'easeOut' }}
  />
)

interface PalProps {
  type: PalType
  size?: number
  state?: PalState
  /** Reacts to the pointer and to being poked. */
  interactive?: boolean
  paused?: boolean
}

/** Mochi: a squishy rice cake with a leaf on its head. It squishes, wobbles and blushes. */
const Mochi: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  return (
    <g>
      <defs>
        <linearGradient id="mochi-body" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#FFF6F8" />
          <stop offset="1" stopColor="#F6CBD8" />
        </linearGradient>
      </defs>
      <motion.g
        style={own()}
        animate={state === 'sleeping' ? { scaleY: [1, 1.04, 1], scaleX: [1, 0.98, 1] } : state === 'working' ? { y: [0, 1.5, 0] } : { scaleY: [1, 1.025, 1], scaleX: [1, 0.99, 1] }}
        transition={{ duration: state === 'sleeping' ? 3.4 : state === 'working' ? 0.5 : 2.6, repeat: Infinity, ease: 'easeInOut' }}
      >
        <path d="M14 62 C14 36 30 28 50 28 C70 28 86 36 86 62 C86 80 72 86 50 86 C28 86 14 80 14 62 Z" fill="url(#mochi-body)" />
        <ellipse cx="38" cy="40" rx="9" ry="4.5" fill="#fff" opacity="0.55" transform="rotate(-18 38 40)" />
        <path d="M50 29 C46 20 38 18 34 21 C38 26 44 28 50 29 Z" fill="#8FD19E" />
        <path d="M50 29 C52 22 58 19 63 21 C60 26 55 28 50 29 Z" fill="#6FBE86" />
        <Cheeks y={64} gap={21} strong={life.mood === 'love'} />
        <Eyes y={58} gap={13} r={3.4} blink={life.blink} state={state} mood={life.mood} look={look} />
        <Mouth y={67} mood={life.mood} state={state} />
      </motion.g>
    </g>
  )
}

/** Bun: a bunny whose ears flop on their own and fly up when it hops. */
const Bun: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  const droop = state === 'sleeping'
  const ear = (x: number, phase: number, tilt: number) => (
    <motion.g
      style={own()}
      initial={false}
      animate={droop ? { rotate: tilt * 2.2 } : { rotate: [tilt, tilt + 5, tilt, tilt - 3, tilt] }}
      transition={droop ? { duration: 0.6 } : { duration: 3.6, repeat: Infinity, ease: 'easeInOut', delay: phase }}
    >
      <ellipse cx={x} cy={25} rx={8.5} ry={21} fill="#F1ECFF" />
      <ellipse cx={x} cy={27} rx={4.2} ry={15} fill="#F7B6CB" />
    </motion.g>
  )
  return (
    <g>
      {ear(36, 0, -6)}
      {ear(64, 0.7, 6)}
      <motion.g
        style={own()}
        animate={state === 'sleeping' ? { scaleY: [1, 1.03, 1] } : state === 'working' ? { y: [0, 1.2, 0] } : { scaleY: [1, 1.02, 1] }}
        transition={{ duration: state === 'working' ? 0.5 : 2.8, repeat: Infinity, ease: 'easeInOut' }}
      >
        <ellipse cx="50" cy="66" rx="31" ry="27" fill="#F1ECFF" />
        <ellipse cx="50" cy="78" rx="19" ry="11" fill="#FFFFFF" opacity="0.7" />
        <Cheeks y={68} gap={21} strong={life.mood === 'love'} />
        <Eyes y={61} gap={13} r={3.3} blink={life.blink} state={state} mood={life.mood} look={look} />
        <path d="M47.5 66 L52.5 66 L50 69 Z" fill="#F08FAE" />
        <Mouth y={71} mood={life.mood} state={state} />
        {life.mood === 'love' && <rect x="47.5" y="75" width="5" height="4.5" rx="1" fill="#fff" />}
      </motion.g>
    </g>
  )
}

/** Pip: a round little chick. It flaps when it hops and tilts its head, curious. */
const Pip: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  const flap = life.pokes
  return (
    <g>
      <g stroke="#F59A2B" strokeWidth="3" strokeLinecap="round">
        <path d="M42 86 L40 93 M42 86 L45 92" />
        <path d="M58 86 L56 92 M58 86 L61 93" />
      </g>
      <motion.g
        style={own()}
        animate={state === 'sleeping' ? { scaleY: [1, 1.03, 1] } : state === 'working' ? { y: [0, 1.2, 0] } : { rotate: [0, 2.5, 0, -2.5, 0] }}
        transition={{ duration: state === 'working' ? 0.45 : state === 'sleeping' ? 3.2 : 4, repeat: Infinity, ease: 'easeInOut' }}
      >
        <motion.g key={`wl${flap}`} style={own('100% 20%')} initial={{ rotate: 0 }} animate={{ rotate: flap ? [0, -35, 0, -25, 0] : 0 }} transition={{ duration: 0.5 }}>
          <ellipse cx="17" cy="62" rx="7" ry="12" fill="#FFC929" transform="rotate(12 17 62)" />
        </motion.g>
        <motion.g key={`wr${flap}`} style={own('0% 20%')} initial={{ rotate: 0 }} animate={{ rotate: flap ? [0, 35, 0, 25, 0] : 0 }} transition={{ duration: 0.5 }}>
          <ellipse cx="83" cy="62" rx="7" ry="12" fill="#FFC929" transform="rotate(-12 83 62)" />
        </motion.g>
        <circle cx="50" cy="58" r="31" fill="#FFD84D" />
        <ellipse cx="50" cy="73" rx="18" ry="12" fill="#FFEA94" opacity="0.8" />
        <path d="M44 28 Q42 19 46 17 M50 27 Q50 16 54 15 M56 28 Q60 20 63 21" stroke="#F5B81E" strokeWidth="3.2" strokeLinecap="round" fill="none" />
        <Cheeks y={62} gap={21} color="#FF9F7A" strong={life.mood === 'love'} />
        <Eyes y={53} gap={13} r={3.4} blink={life.blink} state={state} mood={life.mood} look={look} />
        <path d="M45 60 Q50 57.5 55 60 Q52.5 67 50 67 Q47.5 67 45 60 Z" fill="#FF9433" />
      </motion.g>
    </g>
  )
}

/** Toasty: a slice of toast with a pat of butter. Poke it enough and it browns. */
const Toasty: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  const toast = Math.min(1, life.pokes / 8)
  const crust = toast > 0.7 ? '#9C5E2E' : toast > 0.35 ? '#C98641' : '#DDA05A'
  const crumb = toast > 0.7 ? '#D9A55F' : toast > 0.35 ? '#EDC27A' : '#F8DC9A'
  return (
    <g>
      <motion.g
        style={own()}
        animate={state === 'sleeping' ? { scaleY: [1, 1.03, 1] } : state === 'working' ? { y: [0, 1.2, 0] } : { rotate: [-2, 2, -2] }}
        transition={{ duration: state === 'working' ? 0.5 : state === 'sleeping' ? 3.4 : 3.6, repeat: Infinity, ease: 'easeInOut' }}
      >
        <path d="M20 88 V50 C8 46 8 22 32 21 C38 11 62 11 68 21 C92 22 92 46 80 50 V88 Q50 93 20 88 Z" fill={crust} style={{ transition: 'fill 0.8s' }} />
        <path d="M26 84 V48 C17 45 17 27 34 26.5 C40 18 60 18 66 26.5 C83 27 83 45 74 48 V84 Q50 88 26 84 Z" fill={crumb} style={{ transition: 'fill 0.8s' }} />
        <rect x="55" y="30" width="14" height="11" rx="2.5" fill="#FFE680" transform="rotate(8 62 35)" />
        <rect x="56.5" y="31.5" width="5" height="3" rx="1" fill="#fff" opacity="0.6" transform="rotate(8 62 35)" />
        <Cheeks y={62} gap={19} color="#F28F73" strong={life.mood === 'love' || toast > 0.7} />
        <Eyes y={54} gap={12} r={3.3} blink={life.blink} state={state} mood={toast > 0.7 && life.mood === 'calm' ? 'dizzy' : life.mood} look={look} />
        <Mouth y={67} mood={life.mood} state={state} />
      </motion.g>
      <AnimatePresence>
        {toast > 0.7 && (
          <motion.g key="smoke" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
            {[0, 1, 2].map((i) => (
              <motion.circle key={i} cx={38 + i * 12} r="3" fill="#B8B2BC" initial={{ cy: 22, opacity: 0.7 }} animate={{ cy: [22, 6], opacity: [0.7, 0], r: [2.5, 5] }} transition={{ duration: 1.6, repeat: Infinity, delay: i * 0.5 }} />
            ))}
          </motion.g>
        )}
      </AnimatePresence>
    </g>
  )
}

/** Jelly: a jellyfish that floats, pulses and trails four waving tentacles. */
const Jelly: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  const still = state === 'sleeping'
  const wave = (x: number, phase: number) => (
    <motion.path
      key={x}
      stroke="#BFA9FF"
      strokeWidth="4.2"
      strokeLinecap="round"
      fill="none"
      initial={false}
      animate={{ d: [`M${x} 60 Q${x - 5} 70 ${x} 78 T${x} 94`, `M${x} 60 Q${x + 5} 70 ${x} 78 T${x} 94`, `M${x} 60 Q${x - 5} 70 ${x} 78 T${x} 94`] }}
      transition={{ duration: still ? 4 : 2.2, repeat: Infinity, ease: 'easeInOut', delay: phase }}
    />
  )
  return (
    <g>
      <defs>
        <linearGradient id="jelly-bell" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#CDE9FF" />
          <stop offset="1" stopColor="#C9B5FF" />
        </linearGradient>
      </defs>
      <motion.g
        style={own('50% 30%')}
        animate={{ y: [0, -4, 0], scaleY: state === 'working' ? [1, 0.94, 1] : [1, 0.97, 1], scaleX: state === 'working' ? [1, 1.05, 1] : [1, 1.02, 1] }}
        transition={{ duration: state === 'working' ? 0.9 : still ? 4 : 2.6, repeat: Infinity, ease: 'easeInOut' }}
      >
        {[34, 44, 56, 66].map((x, i) => wave(x, i * 0.3))}
        <path d="M16 58 C16 30 32 16 50 16 C68 16 84 30 84 58 Q84 64 77 64 L23 64 Q16 64 16 58 Z" fill="url(#jelly-bell)" />
        <ellipse cx="36" cy="30" rx="10" ry="5" fill="#fff" opacity="0.55" transform="rotate(-24 36 30)" />
        <Cheeks y={52} gap={21} color="#F59CC8" strong={life.mood === 'love'} />
        <Eyes y={44} gap={13} r={3.4} blink={life.blink} state={state} mood={life.mood} look={look} />
        <Mouth y={55} mood={life.mood} state={state} />
      </motion.g>
    </g>
  )
}

/** Cloudy: a fluffy cloud. It rains tiny drops while you work. */
const Cloudy: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  return (
    <g>
      <defs>
        <linearGradient id="cloudy-body" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#FFFFFF" />
          <stop offset="1" stopColor="#CFE1F7" />
        </linearGradient>
      </defs>
      {state === 'working' &&
        [38, 50, 62].map((x, i) => (
          <motion.ellipse key={x} cx={x} rx="1.6" ry="3" fill="#7FB4F0" initial={{ cy: 76, opacity: 0 }} animate={{ cy: [76, 92], opacity: [0, 1, 0] }} transition={{ duration: 0.9, repeat: Infinity, delay: i * 0.3, ease: 'easeIn' }} />
        ))}
      <motion.g style={own()} animate={{ scaleY: [1, 1.03, 1], scaleX: [1, 0.985, 1], x: state === 'sleeping' ? 0 : [-2, 2, -2] }} transition={{ duration: state === 'sleeping' ? 3.6 : 3.2, repeat: Infinity, ease: 'easeInOut' }}>
        <g fill="url(#cloudy-body)">
          <circle cx="30" cy="60" r="19" />
          <circle cx="50" cy="46" r="25" />
          <circle cx="72" cy="58" r="21" />
          <rect x="28" y="56" width="46" height="23" rx="11" />
        </g>
        <ellipse cx="42" cy="36" rx="9" ry="4" fill="#fff" opacity="0.7" transform="rotate(-18 42 36)" />
        <Cheeks y={62} gap={21} color="#F5A3C0" strong={life.mood === 'love'} />
        <Eyes y={55} gap={13} r={3.3} blink={life.blink} state={state} mood={life.mood} look={look} />
        <Mouth y={65} mood={life.mood} state={state} />
      </motion.g>
    </g>
  )
}

/** Boba: a cup of milk tea whose pearls bounce, with a straw that sways. */
const Boba: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  const pearls: [number, number][] = [[39, 82], [48, 85], [57, 82], [66, 85], [44, 77], [54, 77], [62, 77]]
  return (
    <g>
      <motion.g style={own()} animate={state === 'sleeping' ? { scaleY: [1, 1.02, 1] } : { rotate: [-1.5, 1.5, -1.5] }} transition={{ duration: state === 'working' ? 0.6 : 3.4, repeat: Infinity, ease: 'easeInOut' }}>
        <motion.rect x="55" y="4" width="6" height="34" rx="3" fill="#F48FB1" style={own()} animate={{ rotate: [-6, 4, -6] }} transition={{ duration: 3, repeat: Infinity, ease: 'easeInOut' }} />
        <path d="M27 32 L73 32 L67 88 Q50 93 33 88 Z" fill="#EBCDA3" />
        <path d="M30 56 L70 56 L67 88 Q50 93 33 88 Z" fill="#D9B07F" opacity="0.7" />
        <path d="M24 32 Q24 20 50 20 Q76 20 76 32 Z" fill="#fff" opacity="0.92" />
        <rect x="24" y="30" width="52" height="5" rx="2.5" fill="#F3EFF7" />
        <g fill="#3A2A2A">
          {pearls.map(([x, y], i) => (
            <motion.circle key={i} cx={x} r="4.6" initial={{ cy: y }} animate={{ cy: state === 'sleeping' ? y : [y, y - 2.5, y] }} transition={{ duration: 1.6, repeat: Infinity, delay: i * 0.18, ease: 'easeInOut' }} />
          ))}
        </g>
        <Cheeks y={58} gap={17} strong={life.mood === 'love'} />
        <Eyes y={50} gap={11} r={3.2} blink={life.blink} state={state} mood={life.mood} look={look} />
        <Mouth y={61} mood={life.mood} state={state} />
      </motion.g>
    </g>
  )
}

/** Pengu: a chubby penguin that waddles side to side and flaps its flippers. */
const Pengu: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  const flap = life.pokes
  return (
    <g>
      <g fill="#FF9F43">
        <ellipse cx="40" cy="90" rx="8" ry="3.4" />
        <ellipse cx="60" cy="90" rx="8" ry="3.4" />
      </g>
      <motion.g style={own()} animate={state === 'sleeping' ? { scaleY: [1, 1.025, 1] } : { rotate: state === 'working' ? [0, 0] : [-4, 4, -4] }} transition={{ duration: state === 'sleeping' ? 3.4 : 2.4, repeat: Infinity, ease: 'easeInOut' }}>
        <motion.g key={`fl${flap}`} style={own('100% 10%')} animate={{ rotate: flap ? [0, -40, 0, -30, 0] : 0 }} transition={{ duration: 0.55 }}>
          <ellipse cx="17" cy="62" rx="6.5" ry="15" fill="#27324D" transform="rotate(14 17 62)" />
        </motion.g>
        <motion.g key={`fr${flap}`} style={own('0% 10%')} animate={{ rotate: flap ? [0, 40, 0, 30, 0] : 0 }} transition={{ duration: 0.55 }}>
          <ellipse cx="83" cy="62" rx="6.5" ry="15" fill="#27324D" transform="rotate(-14 83 62)" />
        </motion.g>
        <ellipse cx="50" cy="58" rx="31" ry="33" fill="#2E3A59" />
        <ellipse cx="50" cy="66" rx="21" ry="25" fill="#F7F9FC" />
        <circle cx="38" cy="47" r="9" fill="#F7F9FC" />
        <circle cx="62" cy="47" r="9" fill="#F7F9FC" />
        <Cheeks y={60} gap={18} strong={life.mood === 'love'} />
        <Eyes y={47} gap={12} r={3.2} blink={life.blink} state={state} mood={life.mood} look={look} />
        <path d="M44.5 54 Q50 51 55.5 54 Q52.5 60.5 50 60.5 Q47.5 60.5 44.5 54 Z" fill="#FF9F43" />
      </motion.g>
    </g>
  )
}

/** Waffle: a square waffle with butter on top and syrup that drips now and then. */
const Waffle: React.FC<{ life: ReturnType<typeof usePalLife>; state: PalState }> = ({ life, state }) => {
  const look = { x: life.lookX.get(), y: life.lookY.get() }
  return (
    <g>
      <motion.g style={own()} animate={state === 'sleeping' ? { scaleY: [1, 1.025, 1] } : state === 'working' ? { y: [0, 1.2, 0] } : { scaleY: [1, 1.02, 1], scaleX: [1, 0.99, 1] }} transition={{ duration: state === 'working' ? 0.5 : 2.8, repeat: Infinity, ease: 'easeInOut' }}>
        <rect x="14" y="22" width="72" height="66" rx="14" fill="#E5B25D" />
        <g stroke="#C98B33" strokeWidth="2.2" strokeLinecap="round" opacity="0.8">
          <path d="M38 24 V86 M62 24 V86 M16 44 H84 M16 66 H84" />
        </g>
        <path d="M14 36 Q14 22 28 22 H72 Q86 22 86 36 Q80 40 76 36 Q72 46 66 38 Q62 34 56 38 Q52 48 46 38 Q40 34 34 38 Q28 46 24 36 Q18 40 14 36 Z" fill="#B8651E" />
        <motion.ellipse cx="46" rx="2.6" ry="3.6" fill="#B8651E" initial={{ cy: 44, opacity: 0 }} animate={{ cy: [44, 72], opacity: [0, 1, 0] }} transition={{ duration: 2.4, repeat: Infinity, repeatDelay: 2.5, ease: 'easeIn' }} />
        <rect x="55" y="23" width="15" height="11" rx="2.5" fill="#FFE680" transform="rotate(6 62 28)" />
        <Cheeks y={64} gap={20} strong={life.mood === 'love'} />
        <Eyes y={55} gap={13} r={3.4} blink={life.blink} state={state} mood={life.mood} look={look} />
        <Mouth y={68} mood={life.mood} state={state} />
      </motion.g>
    </g>
  )
}

const BODY: Record<PalType, typeof Mochi> = { mochi: Mochi, bun: Bun, pip: Pip, toasty: Toasty, jelly: Jelly, cloudy: Cloudy, boba: Boba, pengu: Pengu, waffle: Waffle }

/** Where a pal's night cap sits when it sleeps: the top of its head. */
const CAP: Record<PalType, { x: number; y: number }> = {
  mochi: { x: 56, y: 27 },
  bun: { x: 56, y: 44 },
  pip: { x: 54, y: 29 },
  toasty: { x: 52, y: 15 },
  jelly: { x: 56, y: 18 },
  cloudy: { x: 54, y: 27 },
  boba: { x: 54, y: 22 },
  pengu: { x: 56, y: 28 },
  waffle: { x: 54, y: 22 },
}

const Cap: React.FC<{ at: { x: number; y: number } }> = ({ at }) => (
  <g transform={`translate(${at.x} ${at.y}) rotate(14)`}>
    <motion.g initial={{ opacity: 0, y: -8 }} animate={{ opacity: 1, y: 0 }}>
      <path d="M-13 0 Q-6 -24 12 -17 Q9 -8 14 0 Z" fill="#6B7BFF" />
      <rect x="-14" y="-2.5" width="28" height="6" rx="3" fill="#fff" />
      <circle cx="12.5" cy="-18" r="4.2" fill="#fff" />
    </motion.g>
  </g>
)


/** A companion drawn here: the same states as the bot-avatars ones, a few more reactions. */
export const Pal: React.FC<PalProps> = ({ type, size = 64, state = 'default', interactive = true, paused = false }) => {
  const life = usePalLife(type, state, interactive, paused)
  const [, tick] = useState(0)
  // The eyes read the spring's value, so redraw while it moves.
  useEffect(() => {
    if (!interactive || life.still || state === 'sleeping') return
    const off = [life.lookX.on('change', () => tick((n) => n + 1)), life.lookY.on('change', () => tick((n) => n + 1))]
    return () => off.forEach((stop) => stop())
  }, [interactive, life.still, state, life.lookX, life.lookY])
  const Body = BODY[type]
  // The shadow shrinks as the pal rises on a hop.
  return (
    <svg viewBox="0 0 100 100" width={size} height={size} role="img" aria-label={`${type} companion`} className={interactive ? 'pointer-events-auto cursor-pointer select-none' : 'select-none'} style={{ overflow: 'visible' }} onClick={interactive ? life.poke : undefined}>
      <ellipse cx="50" cy="93" rx="26" ry="4" fill="#000" opacity="0.28" />
      <motion.g animate={life.body} style={own()}>
        <Body life={life} state={state} />
      </motion.g>
      {state === 'sleeping' && <Cap at={CAP[type]} />}
      <AnimatePresence>
        {life.mood === 'love' && (
          <g key={`hearts${life.hearts}`}>
            <Heart x={38} delay={0} color="#FF6B8B" />
            <Heart x={52} delay={0.18} color="#FF8FA8" />
            <Heart x={64} delay={0.36} color="#FF6B8B" />
          </g>
        )}
      </AnimatePresence>
    </svg>
  )
}
