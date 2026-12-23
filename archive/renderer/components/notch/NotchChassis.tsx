import React, { useEffect, useRef, useState } from 'react'
import { AnimatePresence, animate, motion, useMotionValue, useReducedMotion } from 'motion/react'
import { FLICK_SPEED, calmTween, contentReveal, dockEnter, dockExit, dockOffset, easeOut, instant, notch as spring, notchMomentum } from '../../lib/motion'
import { rectsKey } from '../../lib/geometry'
import { LockIcon, PowerIcon } from '../ui/DockIcons'
import { DockSideContext, RailButton, railLabel, type DockSide } from './ViewSwitcher'

/** The top bar: the notch itself when closed. Open, the controls live on the
 *  rail beside the notch, so the bar shrinks to a sliver of top margin. */
export const BAR_CLOSED = 30
export const BAR_OPEN = 6
/** Closed and tucked behind a browser: a sliver at the screen's edge, still easy to hover. */
const BAR_TUCKED = 6
/** The open notch's padding around its content: tight and even on every side
 *  (the sliver of bar plus PAD_TOP makes the top match). Views size themselves
 *  as content + CHROME_X / CHROME_Y. */
export const PAD = 12
const PAD_TOP = PAD - BAR_OPEN
export const CHROME_X = PAD * 2
export const CHROME_Y = BAR_OPEN + PAD_TOP + PAD

/** How far past its edge the pointer may drift before the notch lets go.
 *  Keep tight so sliding off the pill closes instead of owning a large dead zone. */
const LEAVE_MARGIN = 12
/** Extra slack while open: just enough to reach the dock/tray without a huge halo. */
const LEAVE_MARGIN_OPEN_EXTRA = 20
/** Band at the shell top while open (menu strip ↔ shell). Sized to the shell —
 *  never full-screen width, or the whole top edge keeps the notch open. */
const TOP_HOVER_BRIDGE_PX = 10
/** Band under the shell while open (panel ↔ Home/Widgets/Lock rail). Gap is ~4px;
 *  only bridge that, not a tall hover sheet under the island. */
const DOCK_APPROACH_BRIDGE_PX = 36
/** Side band when the dock hangs left/right. */
const SIDE_APPROACH_BRIDGE_PX = 28
/** Past the margin but not moving (a quick flick away, then stillness): how
 *  long before the notch lets go anyway. */
const AWAY_STILL_MS = 280
/** While open, require this far past the leave margin before an immediate flick-close. */
const FLICK_CLOSE_EXTRA_OPEN = 20
/** Arm before hover-open so a fast graze while sliding past does not expand the island. */
const OPEN_ARM_MS = 55

/**
 * Motion animates numbers, not custom properties, so the notch radius cannot
 * be a class the way the cards' is. Reading the token at runtime keeps
 * globals.css the single place these values are defined.
 */
const radiusToken = (name: string, fallback: number) => {
  if (typeof window === 'undefined') return fallback
  const raw = getComputedStyle(document.documentElement).getPropertyValue(name)
  const parsed = Number.parseFloat(raw)
  return Number.isFinite(parsed) ? parsed : fallback
}

import type { NotchStyle } from '../widgets/SettingsPanel'
import { Backdrop } from './Backdrop'

interface NotchChassisProps {
  /** The collapsed bar's content. A function gets the open state, for content
   *  that should step aside once the notch opens. */
  children?: React.ReactNode | ((isOpen: boolean) => React.ReactNode)
  /** Rendered only while expanded, below the collapsed bar. */
  expandedContent?: React.ReactNode
  /** Must stay under STRIP_HEIGHT in main.ts, or the window clips it. */
  expandedWidth?: number
  expandedHeight?: number
  /** Rendered behind everything, inside the shell's rounded clip. Receives the
   *  open state so it can stay out of the way while collapsed. */
  ambient?: (isOpen: boolean) => React.ReactNode
  /** The dock's circles, views and controls, floating under the notch while
   *  it is open. The lock is added at its end. */
  rail?: React.ReactNode
  /** Where the dock sits. */
  dockSide?: DockSide
  /** A bar floating under the notch while open (the apps), below the dock if that is under it too. */
  below?: React.ReactNode
  /** Where that bar sits: under the notch, or hanging beside it. */
  belowSide?: 'left' | 'right' | 'bottom'
  /** How wide the closed notch is; it widens for a moment, as the Island does. */
  closedWidth?: number
  /** Circles beside the closed notch, one per running thing; each is gone once the notch opens.
   *  Each keeps to its own hover: the notch does not open for them. */
  satellitesLeft?: React.ReactNode
  satellitesRight?: React.ReactNode
  /** How tall the closed notch is; it grows for a moment to hold a two-line banner. */
  closedHeight?: number
  /** Holds the notch open regardless of hover — for a running timer, say. */
  keepOpen?: boolean
  /** Told whenever the notch opens or closes. */
  onOpenChange?: (open: boolean) => void
  /** Bumped to fold the notch away now, even under the pointer. */
  closeKey?: number
  /** A browser is in front: closed, the notch shrinks to a sliver out of its tabs' way. */
  tucked?: boolean
  /** How big the dock's buttons and icons are, 1 = default. Its labels keep their size. */
  dockScale?: number
  /** Scroll wheel on the closed bar (e.g. cycle live activities). */
  onClosedWheel?: (event: React.WheelEvent) => void
  className?: string
  /** Material / theme appearance of the notch shell. */
  notchStyle?: NotchStyle
}

/** The little inverted corners where the notch meets the screen's edge, and
 *  the dock and apps tray: the surface's own colour, solid. */
const CORNER_FILLS: Record<NotchStyle, string> = {
  black: '#000000',
  glass: 'rgb(20, 20, 24)',
}

/** How far the curves at the notch's top corners reach out along the screen's edge. */
const EAR = 10

/**
 * One of the two small curves where the notch meets the top of the screen,
 * flaring outward so the notch reads as part of the edge, like a MacBook's.
 * It shows the notch's own surface: the Default colour, or the same Glass
 * backdrop, lined up with it.
 */
const Ear: React.FC<{ side: 'left' | 'right'; notchStyle: NotchStyle }> = ({ side, notchStyle }) => {
  const ref = useRef<HTMLDivElement>(null)
  const isLeft = side === 'left'
  const width = EAR + 1
  const height = EAR
  const fill = notchStyle === 'black' ? 'var(--notch-ear, #000000)' : CORNER_FILLS[notchStyle]
  const clipId = `ear-clip-${side}`

  // Apple continuous curvature (cubic bezier approximating squircle flare):
  // Left ear: connects horizontal bezel at (0, 0) to vertical notch wall at (EAR, EAR)
  // Right ear: connects horizontal bezel at (width, 0) to vertical notch wall at (1, EAR)
  const pathD = isLeft
    ? `M 0 0 L ${width} 0 L ${width} ${height} L ${EAR} ${height} C ${EAR} ${height * 0.45} ${EAR * 0.45} 0 0 0 Z`
    : `M 0 0 L ${width} 0 C ${width - EAR * 0.45} 0 1 ${height * 0.45} 1 ${height} L 0 ${height} Z`

  return (
    <div
      ref={ref}
      aria-hidden
      className="pointer-events-none absolute top-0 isolate z-10"
      style={{
        width,
        height,
        [side]: -EAR,
      }}
    >
      <svg
        viewBox={`0 0 ${width} ${height}`}
        width={width}
        height={height}
        className="absolute inset-0 block overflow-visible"
        aria-hidden
      >
        <defs>
          <clipPath id={clipId}>
            <path d={pathD} />
          </clipPath>
        </defs>
        <path d={pathD} fill={fill} />
      </svg>
      {notchStyle !== 'black' && (
        <div
          className="absolute inset-0 overflow-hidden"
          style={{ clipPath: `url(#${clipId})`, WebkitClipPath: `url(#${clipId})` }}
        >
          <Backdrop kind={notchStyle} host={ref} />
        </div>
      )}
    </div>
  )
}

/** Closes Blobi until it is opened again from the Start menu. */
const QuitButton: React.FC = () => (
  <RailButton label="Close Blobi" onClick={() => window.bridge?.send('app:quit')}>
    <PowerIcon />
  </RailButton>
)

/**
 * The notch itself, drawn inside the full-width invisible strip window.
 *
 * Geometry lives here rather than in the BrowserWindow, so sizes and motion
 * hot-reload. The only hard limit is STRIP_HEIGHT in main.ts: the expanded
 * height must stay under it or the window clips the element.
 */
export const NotchChassis: React.FC<NotchChassisProps> = ({
  children,
  expandedContent,
  expandedWidth = 340,
  expandedHeight = 132,
  ambient,
  rail,
  dockSide = 'bottom',
  below,
  belowSide = 'bottom',
  closedWidth = 240,
  closedHeight = BAR_CLOSED,
  satellitesLeft,
  satellitesRight,
  keepOpen = false,
  onOpenChange,
  closeKey = 0,
  tucked = false,
  dockScale = 1,
  onClosedWheel,
  className = '',
  notchStyle = 'black',
}) => {
  const [isHovered, setIsHovered] = useState(false)


  const [isPinned, setIsPinned] = useState(false)

  // Opened from the keyboard (the global shortcut): it holds open, and keeps its
  // dock in view, since without a pointer there is no hovering to bring it back.
  const [byKeyboard, setByKeyboard] = useState(false)

  const isOpen = isHovered || isPinned || keepOpen || byKeyboard
  const sliver = tucked && !isOpen
  // Locked open, the dock and apps bar step away until the pointer is back on
  // the notch, so a pinned notch is just its content. Hovering brings them
  // back, and with them the lock to unpin.
  const showChrome = isOpen && (!isPinned || isHovered || byKeyboard)
  useEffect(() => onOpenChange?.(isOpen), [isOpen])

  /** Set by a keyboard action (the shortcut, Esc): the next resize lands at once. */
  const byKey = useRef(false)
  const closeKeyboard = () => {
    byKey.current = true
    setByKeyboard(false)
    setIsHovered(false)
    window.bridge?.send('notch:keyboard', false)
  }
  // The shortcut toggles it; Esc folds it away; focus goes to the first thing
  // in it, so Tab and Enter work from there.
  useEffect(
    () =>
      window.bridge?.on('notch:toggle', () => {
        if (byKeyboard || isPinned) {
          setIsPinned(false)
          closeKeyboard()
          return
        }
        byKey.current = true
        setByKeyboard(true)
        window.bridge?.send('notch:keyboard', true)
        setTimeout(() => shellRef.current?.querySelector<HTMLElement>('button, [tabindex="0"], textarea, input')?.focus(), 450)
      }),
    [byKeyboard, isPinned],
  )
  useEffect(() => {
    if (!isOpen) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return
      setIsPinned(false)
      closeKeyboard()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [isOpen])

  // Resolved after mount so server-rendered markup and the client agree.
  const [radius, setRadius] = useState({ closed: 15, open: 36 })
  useEffect(() => {
    setRadius({
      closed: radiusToken('--radius-notch-closed', 15),
      open: radiusToken('--radius-notch-open', 36),
    })
  }, [])

  // One driver for the shell's size, its corner radius and its bar height. They
  // used to be four separate `animate` props; now one effect hands all four the
  // same spring in the same tick, so they cannot drift apart, and a re-target
  // starts from each value's live position and velocity (motion values keep both).
  const targetW = isOpen ? expandedWidth : closedWidth
  const targetH = isOpen ? expandedHeight : sliver ? BAR_TUCKED : closedHeight
  const targetBar = isOpen ? BAR_OPEN : closedHeight
  const targetRadius = isOpen ? radius.open : radius.closed
  const widthMV = useMotionValue(targetW)
  const heightMV = useMotionValue(targetH)
  const barMV = useMotionValue(targetBar)
  const radiusMV = useMotionValue(targetRadius)
  /** Set when the pointer left with speed: the next close may overshoot a little. */
  const flickClose = useRef(false)
  const calm = useReducedMotion()
  useEffect(() => {
    // Only a close consumes the flag. If the notch stayed open (pinned, keepOpen)
    // the flag is dropped, so it cannot leak into a later open or resize.
    // A keyboard action lands at once; reduced motion is a short even tween, not a spring;
    // a flick away may overshoot a little; anything else is the notch's own spring.
    const transition = byKey.current ? instant : calm ? calmTween : flickClose.current && !isOpen ? notchMomentum : spring
    byKey.current = false
    flickClose.current = false
    animate(widthMV, targetW, transition)
    animate(heightMV, targetH, transition)
    animate(barMV, targetBar, transition)
    animate(radiusMV, targetRadius, transition)
  }, [targetW, targetH, targetBar, targetRadius])

  // A pointer-driven change is never a keyboard one: it clears a flag a key press left behind
  // (Esc while pinned changes nothing, so nothing consumed it).
  const setHover = (over: boolean) => {
    byKey.current = false
    setIsHovered(over)
  }

  /** Chrome attached to the shell (dock, tray, approach bridges). Closed: shell only. */
  const chromeParts = (): HTMLElement[] =>
    [
      shellRef.current,
      isOpen ? stripBridgeRef.current : null,
      isOpen && dockSide === 'bottom' ? dockApproachBridgeRef.current : null,
      isOpen && (dockSide === 'left' || dockSide === 'right') ? sideApproachBridgeRef.current : null,
      isOpen ? railBottomRef.current : null,
      isOpen ? railLeftRef.current : null,
      isOpen ? railRightRef.current : null,
      isOpen ? belowBottomRef.current : null,
      isOpen ? belowLeftRef.current : null,
      isOpen ? belowRightRef.current : null,
    ].filter(Boolean) as HTMLElement[]

  /** Hit-test rects for main: chrome + every `data-notch-part` (menu strip, satellites, flyouts). */
  const hitParts = (): HTMLElement[] => [
    ...chromeParts(),
    ...Array.from(document.querySelectorAll<HTMLElement>('[data-notch-part]')),
  ]

  /** Leave-distance only: shell/chrome + open flyouts. Menu strip / satellite circles are
   *  hit-tested separately so they do not inflate the stay-open hover halo. */
  const leaveParts = (): HTMLElement[] => [
    ...chromeParts(),
    ...Array.from(document.querySelectorAll<HTMLElement>('[data-notch-part][role="dialog"]')),
  ]

  const distance = (x: number, y: number) => {
    const list = leaveParts()
    if (list.length === 0) return Number.POSITIVE_INFINITY
    return Math.min(
      ...list.map((el) => {
        const r = el.getBoundingClientRect()
        return Math.hypot(Math.max(r.left - x, 0, x - r.right), Math.max(r.top - y, 0, y - r.bottom))
      }),
    )
  }
  // Asked to fold away: let go of the hover. The pointer has to leave and
  // come back to open it again, so it does not spring straight back open.
  useEffect(() => {
    if (!closeKey) return
    setHover(false)
  }, [closeKey])

  // Leaving is judged from the real pointer, not from the DOM's mouseleave.
  // The window turns click-through the moment the pointer is off the notch,
  // and a quick exit could beat the mouseleave: it never came, and the notch
  // stayed open. So while hovered, the pointer's position from the main
  // process (sent whenever it moves) decides, by intent rather than the edge:
  // - within LEAVE_MARGIN (+ slack while open) of the notch, the dock or the tray: stay;
  // - past it and still heading away: close;
  // - past it and then still (a flick away): close after AWAY_STILL_MS;
  // - heading back: stay. The notch also changes size under a still pointer
  //   (a smaller view), which is why the edge alone never closes it.
  useEffect(() => {
    if (!isHovered) return
    let last = 0
    let away: ReturnType<typeof setTimeout> | undefined
    // Pointer speed in px/ms, smoothed over the last few moves. A fast exit
    // carries momentum, so the notch may overshoot a little folding away; a
    // slow drift or a pause closes critically damped.
    let speed = 0
    let prev: { x: number; y: number; t: number } | undefined
    const close = (fast = false) => {
      flickClose.current = fast
      setHover(false)
    }
    const unsubscribe = window.bridge?.on<{ x: number; y: number }>('notch:cursor', ({ x, y }) => {
      const now = performance.now()
      if (prev) speed = speed * 0.5 + (Math.hypot(x - prev.x, y - prev.y) / Math.max(1, now - prev.t)) * 0.5
      prev = { x, y, t: now }
      const d = distance(x, y)
      const margin = isOpen ? LEAVE_MARGIN + LEAVE_MARGIN_OPEN_EXTRA : LEAVE_MARGIN
      if (d <= margin) {
        clearTimeout(away)
        away = undefined
      } else if (away && d > last) {
        // Out past the margin before, and further now: going.
        // While open, skip immediate flick-close until clearly far from chrome —
        // diagonal moves to the dock briefly look like "leaving".
        if (isOpen && d < margin + FLICK_CLOSE_EXTRA_OPEN) {
          clearTimeout(away)
          away = setTimeout(() => close(false), AWAY_STILL_MS)
        } else {
          close(speed > FLICK_SPEED)
        }
      } else if (!away) {
        away = setTimeout(() => close(false), AWAY_STILL_MS)
      } else if (d < last) {
        // Coming back: give it a fresh beat.
        clearTimeout(away)
        away = setTimeout(() => close(false), AWAY_STILL_MS)
      }
      last = d
    })
    return () => {
      unsubscribe?.()
      clearTimeout(away)
    }
  }, [isHovered, isOpen])

  const openArm = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const cancelOpenArm = () => {
    clearTimeout(openArm.current)
    openArm.current = undefined
  }
  /** Intentional hover: short arm filters grazes. Drag onto the pill opens at once. */
  const onEnter = () => {
    cancelOpenArm()
    openArm.current = setTimeout(() => setHover(true), OPEN_ARM_MS)
  }
  const onDragOpen = () => {
    cancelOpenArm()
    setHover(true)
  }

  // mouseleave must NOT clear hover once open. Main turns the window click-through
  // the instant the cursor leaves reported bounds; that fires mouseleave even when
  // the pointer is only crossing the gap toward the dock / menu strip. Closing
  // here collapsed the UI before those controls could be reached. Leave is owned
  // by the notch:cursor distance watcher above. Cancel a pending open arm only.
  const onLeave = (event: React.MouseEvent) => {
    const next = event.relatedTarget
    if (next instanceof Node && hitParts().some((el) => el.contains(next))) return
    if (!isHovered) cancelOpenArm()
  }
  useEffect(() => () => cancelOpenArm(), [])

  // The window is a full-width strip, so the main process cannot simply stop
  // ignoring mouse events — that would hand the whole strip clicks meant for
  // whatever is underneath. It gets the notch's rectangle instead and tests
  // the cursor against it.
  const shellRef = useRef<HTMLDivElement>(null)
  /** Thin shell-top band while open so leave-distance covers the menu-strip gap. */
  const stripBridgeRef = useRef<HTMLDivElement>(null)
  const dockApproachBridgeRef = useRef<HTMLDivElement>(null)
  const sideApproachBridgeRef = useRef<HTMLDivElement>(null)
  const railBottomRef = useRef<HTMLDivElement>(null)
  const railLeftRef = useRef<HTMLDivElement>(null)
  const railRightRef = useRef<HTMLDivElement>(null)
  const belowBottomRef = useRef<HTMLDivElement>(null)
  const belowLeftRef = useRef<HTMLDivElement>(null)
  const belowRightRef = useRef<HTMLDivElement>(null)
  const mainRef = useRef<HTMLElement>(null)
  const satelliteLeftRef = useRef<HTMLDivElement>(null)
  const satelliteRightRef = useRef<HTMLDivElement>(null)
  const hasSatellites = Boolean(satellitesLeft || satellitesRight)

  /** The last bounds sent, so an unchanged notch is not told to main four times a second. */
  const lastBounds = useRef('')

  useEffect(() => {
    const report = (force = false) => {
      const element = shellRef.current
      if (!element) return

      // Include approach bridges: without them main sets click-through in the gap
      // between the panel and the dock/menu strip, which collapses hover.
      const rects = hitParts()
        .map((el) => el.getBoundingClientRect())
        .map((rect) => ({ x: rect.left, y: rect.top, width: rect.width, height: rect.height }))
      const key = rectsKey(rects)
      // Main asks again on its own (a window made, a display changed): that always answers.
      if (!force && key === lastBounds.current) return
      lastBounds.current = key
      window.bridge?.send('notch:bounds', rects)
    }
    const asked = () => report(true)

    report(true)
    window.addEventListener('notch:report-bounds', asked)

    // The shell springs between sizes, so its bounds are only final once the
    // animation settles; an observer catches every frame of that.
    const observer = new ResizeObserver(() => report())
    if (shellRef.current) observer.observe(shellRef.current)
    // The dock mounts and springs in a beat after opening; catch it once settled.
    const late = setTimeout(() => report(), 500)
    // Popovers open and close without resizing anything; a slow re-check while
    // open keeps them clickable.
    // The cards that open under a circle appear without resizing anything either.
    const flyoutOpen = () => document.querySelector('[data-notch-part][role="dialog"]') != null
    const tick = isOpen || hasSatellites || flyoutOpen() ? setInterval(() => report(), 250) : undefined

    return () => {
      window.removeEventListener('notch:report-bounds', asked)
      observer.disconnect()
      clearTimeout(late)
      clearInterval(tick)
    }
  }, [isOpen, expandedWidth, expandedHeight, dockSide, belowSide, hasSatellites, closedWidth])

  useEffect(() => {
    window.bridge?.send('notch:pinned', isPinned)
  }, [isPinned])

  /** The apps tray, in the notch's own surface so the two read as one object:
   *  a short row under the notch, or a column hanging beside it. */
  const tray = (side: 'left' | 'right' | 'bottom') => {
    const ref = side === 'left' ? belowLeftRef : side === 'right' ? belowRightRef : belowBottomRef;
    return (
      <motion.div
        key={`tray-${side}`}
        ref={ref}
        initial={{ opacity: 0, scale: 0.94, ...dockOffset(side) }}
        animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
        // Back the way it came: same spring, same origin, fading faster than it travels.
        exit={{ opacity: 0, scale: 0.94, ...dockOffset(side), pointerEvents: 'none', transition: dockExit }}
        transition={dockEnter(0.06)}
        className={`pointer-events-auto relative isolate border border-transparent ${side === 'bottom' ? 'rounded-[12px] px-3 py-1' : 'rounded-b-[12px] border-t-0 px-1 pb-1.5 pt-2'} ${
          notchStyle === 'black' ? 'bg-[var(--notch-bg,#000000)] shadow-[0_0_0_1px_var(--card-border,rgba(255,255,255,0.08))]' : 'shadow-[0_0_0_1px_rgba(255,255,255,0.1)]'
        }`}
        style={{ background: notchStyle === 'black' ? 'var(--notch-bg, #000000)' : CORNER_FILLS[notchStyle] }}
      >
        {notchStyle !== 'black' && <Backdrop kind={notchStyle} host={ref} />}
        {below}
      </motion.div>
    )
  }

  return (
    <motion.div
      ref={shellRef}
      // Entering a circle beside the notch is not entering the notch: the circle has its own card.
      onMouseEnter={(event) => !(event.target as HTMLElement).closest?.("[data-satellite]") && onEnter()}
      onMouseLeave={onLeave}
      // A drag opens it like a hover, without locking it. Leaving is left to the
      // pointer watch below, which follows a drag too: dragleave fires on every
      // child the drag crosses, so closing on it made the notch flicker.
      onDragEnter={onDragOpen}
      // Size is driven by widthMV / heightMV (see the effect above).
      // The dock reads these: its buttons and icons grow, its label text does not.
      style={{ width: widthMV, height: heightMV, '--dock-btn': `${24 * dockScale}px`, '--dock-icon': dockScale } as unknown as React.CSSProperties}
      className={`relative isolate z-[1] select-none cursor-default ${className}`}
    >
      {/* Shell-width only — a full-viewport top band made the whole screen edge
          keep the notch open while sliding away. */}
      {isOpen && (
        <div
          ref={stripBridgeRef}
          aria-hidden
          className="pointer-events-none absolute inset-x-0 top-0 z-0"
          style={{ height: TOP_HOVER_BRIDGE_PX }}
        />
      )}
      {isOpen && dockSide === 'bottom' && (
        <div
          ref={dockApproachBridgeRef}
          aria-hidden
          className="pointer-events-none absolute inset-x-0 top-full z-0"
          style={{ height: DOCK_APPROACH_BRIDGE_PX }}
        />
      )}
      {isOpen && dockSide === 'left' && (
        <div
          ref={sideApproachBridgeRef}
          aria-hidden
          className="pointer-events-none absolute top-0 right-full z-0 h-full"
          style={{ width: SIDE_APPROACH_BRIDGE_PX }}
        />
      )}
      {isOpen && dockSide === 'right' && (
        <div
          ref={sideApproachBridgeRef}
          aria-hidden
          className="pointer-events-none absolute top-0 left-full z-0 h-full"
          style={{ width: SIDE_APPROACH_BRIDGE_PX }}
        />
      )}

      {/* Beside the closed notch: a second running thing, in a circle of its own. The slot is
          click-through; only the circle in it takes the pointer, and hovering it opens the notch. */}
      {(['left', 'right'] as const).map((side) => (
        <div
          key={side}
          ref={side === 'left' ? satelliteLeftRef : satelliteRightRef}
          data-satellite
          className={`pointer-events-none absolute top-0 flex items-center gap-2 ${side === 'left' ? 'right-full flex-row-reverse pr-3' : 'left-full pl-3'}`}
          style={{ height: BAR_CLOSED }}
        >
          <AnimatePresence>{!isOpen && !sliver && (side === 'left' ? satellitesLeft : satellitesRight)}</AnimatePresence>
        </div>
      ))}

      {!sliver && <Ear side="left" notchStyle={notchStyle} />}
      {!sliver && <Ear side="right" notchStyle={notchStyle} />}

      <motion.main
        ref={mainRef}
        onMouseEnter={onEnter}
        onWheel={(event) => {
          if (!isOpen && !sliver) onClosedWheel?.(event)
        }}
        className={`squircle relative isolate w-full h-full text-white overflow-hidden flex flex-col
                   border border-transparent transition-[background-color] duration-150 ease-out ${notchStyle === 'black' ? 'bg-[var(--notch-bg,#000000)]' : ''}`}
        style={{
          borderTopLeftRadius: 0,
          borderTopRightRadius: 0,
          borderBottomLeftRadius: radiusMV,
          borderBottomRightRadius: radiusMV,
          background: notchStyle === 'black' ? 'var(--notch-bg, #000000)' : CORNER_FILLS[notchStyle],
          boxShadow: isOpen
            ? '0 28px 64px -18px rgba(0,0,0,0.92), 0 0 0 1px rgba(255,255,255,0.1), inset 0 1px 0 rgba(255,255,255,0.14)'
            : '0 10px 28px -6px rgba(0,0,0,0.8), 0 0 0 1px rgba(255,255,255,0.07), inset 0 1px 0 rgba(255,255,255,0.1)',
        }}
      >
        {/* Glass: what the surface shows through, open or closed. */}
        {notchStyle !== 'black' && <Backdrop kind={notchStyle} host={mainRef} />}

        {ambient?.(isOpen)}

        {/* The bar is the notch when closed, and a toolbar when open: it grows
            so the tabs and buttons in it get air rather than filling it. */}
        <motion.div
          // No click-to-lock here: clicking the bar locked the notch open by
          // surprise. Locking is only the lock button on the dock.
          style={{ height: barMV }}
          className="relative flex shrink-0 items-center justify-between px-5"
        >
          <div className="flex min-w-0 flex-1 items-center gap-2">
            {!sliver && (typeof children === 'function' ? children(isOpen) : children)}
          </div>
        </motion.div>

        <AnimatePresence>
          {isOpen && expandedContent && (
            <motion.div
              initial={calm ? { opacity: 0 } : { opacity: 0, y: 12, filter: 'blur(4px)' }}
              animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }}
              exit={
                calm
                  ? { opacity: 0, transition: { duration: 0.12, ease: easeOut } }
                  : { opacity: 0, y: -12, filter: 'blur(4px)', transition: { duration: 0.15, ease: easeOut } }
              }
              transition={calm ? { duration: 0.15, ease: easeOut } : { ...contentReveal, opacity: { duration: 0.18, ease: easeOut } }}
              // Laid out once at the open size, centred, and only uncovered as
              // the shell springs around it. Sized by the shell instead, it was
              // laid out and repainted on every frame of the spring.
              className="absolute"
              style={{
                top: BAR_OPEN,
                left: '50%',
                marginLeft: -expandedWidth / 2,
                width: expandedWidth,
                height: expandedHeight - BAR_OPEN,
                padding: `${PAD_TOP}px ${PAD}px ${PAD}px`,
                willChange: 'opacity, transform, filter',
                transformOrigin: 'top center',
              }}
            >
              {expandedContent}
            </motion.div>
          )}
        </AnimatePresence>
      </motion.main>

      {/* Around the notch while it is open: the dock of tabs and the apps tray.
          Under the notch they stack in one column (tray first, against the
          notch); beside it they hang from the screen's edge, the dock nearest
          the notch and the tray just outside it. The notch grows about its
          centre, so nothing under it slides sideways between views. */}
      <DockSideContext.Provider value={dockSide}>
        <div className="pointer-events-none absolute inset-x-0 top-full z-[2] flex flex-col items-center gap-1.5 pt-1">
          <AnimatePresence>{showChrome && below && belowSide === 'bottom' && tray('bottom')}</AnimatePresence>
          <AnimatePresence>
            {showChrome && rail && dockSide === 'bottom' && (
              <motion.div
                  key="rail-bottom"
                  ref={railBottomRef}
                  initial={{ opacity: 0, scale: 0.92, ...dockOffset('bottom') }}
                  animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
                  exit={{ opacity: 0, scale: 0.92, ...dockOffset('bottom'), pointerEvents: 'none', transition: dockExit }}
                  transition={dockEnter(0.04)}
                  style={{
                    transformOrigin: 'top center',
                    ...({ background: CORNER_FILLS[notchStyle] }),
                  }}
                  className={`pointer-events-auto relative isolate flex items-center gap-[3px] border h-[calc(var(--dock-btn,24px)_+_8px)] rounded-full px-1.5 backdrop-blur-2xl ${
                    notchStyle === 'black'
                      ? 'bg-[#101014]/90 border-white/[0.14] shadow-[0_16px_40px_-6px_rgba(0,0,0,0.85),inset_0_1px_0_rgba(255,255,255,0.22)]'
                      : 'border-white/[0.14] shadow-[0_16px_40px_-6px_rgba(0,0,0,0.85)]'
                  }`}
                >
                  {notchStyle !== 'black' && <Backdrop kind={notchStyle} host={railBottomRef} />}
                  <DockSideContext.Provider value="bottom">
                    {rail}
                  </DockSideContext.Provider>
                  <div className="mx-0.5 h-3.5 w-px bg-white/[0.1]" />
                  {/* The lock: pinning is something you can see and do. */}
                  <motion.button
                    type="button"
                    aria-label={isPinned ? 'Unpin' : 'Pin open'}
                    aria-pressed={isPinned}
                    whileTap={calm ? undefined : { scale: 0.96 }}
                    transition={spring}
                    onClick={(event) => {
                      event.stopPropagation()
                      setIsPinned((pinned) => !pinned)
                    }}
                    className={`group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-ios-blue transition-[background-color,color,transform] duration-150 ease-out ${
                      isPinned ? 'bg-white text-black' : 'text-white/45 [@media(hover:hover)]:hover:bg-white/[0.1] [@media(hover:hover)]:hover:text-white'
                    }`}
                  >
                    <span className="[transform:scale(var(--dock-icon,1))]"><LockIcon open={!isPinned} /></span>
                    <span className={railLabel('bottom')}>{isPinned ? 'Unlock' : 'Keep open'}</span>
                  </motion.button>
                  <QuitButton />
                </motion.div>
            )}
          </AnimatePresence>
        </div>
        {(['left', 'right'] as const).map((side) => (
          <div
            key={side}
            className={`pointer-events-none absolute top-0 z-[2] flex items-start gap-1.5 ${side === 'right' ? 'left-full pl-1.5' : 'right-full flex-row-reverse pr-1.5'}`}
          >
            <AnimatePresence>
              {showChrome && rail && dockSide === side && (
                <motion.div
                key={`rail-${side}`}
                ref={side === 'left' ? railLeftRef : railRightRef}
                initial={{ opacity: 0, scale: 0.92, ...dockOffset(side) }}
                animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
                exit={{ opacity: 0, scale: 0.92, ...dockOffset(side), pointerEvents: 'none', transition: dockExit }}
                transition={{ ...spring, delay: 0.04 }}
                style={{
                  transformOrigin: side === 'right' ? 'top left' : 'top right',
                  ...({ background: CORNER_FILLS[notchStyle] }),
                }}
                className={`pointer-events-auto relative isolate flex flex-col items-center gap-[3px] border w-[calc(var(--dock-btn,24px)_+_8px)] rounded-b-[18px] border-t-0 px-1 pb-1 pt-1.5 ${
                  notchStyle === 'black' ? 'bg-black border-white/[0.08]' : 'border-white/[0.1]'
                }`}
              >
                {notchStyle !== 'black' && <Backdrop kind={notchStyle} host={side === 'left' ? railLeftRef : railRightRef} />}
                <DockSideContext.Provider value={side}>
                  {rail}
                </DockSideContext.Provider>
                <div className="my-0.5 h-px w-3.5 bg-white/[0.1]" />
                {/* The lock: pinning is something you can see and do. */}
                <motion.button
                  type="button"
                  aria-label={isPinned ? 'Unpin' : 'Pin open'}
                  aria-pressed={isPinned}
                  whileTap={calm ? undefined : { scale: 0.96 }}
                  transition={spring}
                  onClick={(event) => {
                    event.stopPropagation()
                    setIsPinned((pinned) => !pinned)
                  }}
                  className={`group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-ios-blue transition-[background-color,color,transform] duration-150 ease-out ${
                    isPinned ? 'bg-white text-black' : 'text-white/45 [@media(hover:hover)]:hover:bg-white/[0.1] [@media(hover:hover)]:hover:text-white'
                  }`}
                >
                  <span className="[transform:scale(var(--dock-icon,1))]"><LockIcon open={!isPinned} /></span>
                  <span className={railLabel(side)}>{isPinned ? 'Unlock' : 'Keep open'}</span>
                </motion.button>
                <QuitButton />
              </motion.div>
              )}
            </AnimatePresence>
            <AnimatePresence>{showChrome && below && belowSide === side && tray(side)}</AnimatePresence>
          </div>
        ))}
      </DockSideContext.Provider>
    </motion.div>
  )
}
