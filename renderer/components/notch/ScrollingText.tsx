import React, { useEffect, useRef, useState } from 'react'

interface ScrollingTextProps {
  children: string
  className?: string
  /** Pixels per second along the scroll segment. */
  speed?: number
  /** Seconds held still at each end before moving again. */
  pause?: number
}

/**
 * Scrolls its text only when the text is actually too wide.
 *
 * Edge fades mask the ends so motion reads as continuous marquee, not a hard
 * clip. CSS keyframes keep this on the compositor; reduced motion holds still.
 */
export const ScrollingText: React.FC<ScrollingTextProps> = ({
  children,
  className = '',
  speed = 28,
  pause = 2,
}) => {
  const containerRef = useRef<HTMLDivElement>(null)
  const textRef = useRef<HTMLSpanElement>(null)
  const [distance, setDistance] = useState(0)
  const [reducedMotion, setReducedMotion] = useState(false)

  useEffect(() => {
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)')
    const apply = () => setReducedMotion(mq.matches)
    apply()
    mq.addEventListener('change', apply)
    return () => mq.removeEventListener('change', apply)
  }, [])

  useEffect(() => {
    const container = containerRef.current
    const text = textRef.current
    if (!container || !text) return

    const measure = () => {
      const overflow = text.scrollWidth - container.clientWidth
      setDistance(overflow > 1 ? overflow : 0)
    }

    measure()

    const observer = new ResizeObserver(measure)
    observer.observe(container)
    return () => observer.disconnect()
  }, [children])

  const scrollDuration = distance > 0 ? distance / speed : 0
  const cycle = scrollDuration * 2 + pause * 2
  const scrolling = distance > 0 && !reducedMotion

  return (
    <div
      ref={containerRef}
      className={`relative overflow-hidden ${className}`}
      style={
        scrolling
          ? {
              maskImage: 'linear-gradient(to right, transparent 0%, black 10%, black 90%, transparent 100%)',
              WebkitMaskImage: 'linear-gradient(to right, transparent 0%, black 10%, black 90%, transparent 100%)',
            }
          : undefined
      }
    >
      <span
        ref={textRef}
        className="inline-block whitespace-nowrap will-change-transform"
        style={
          scrolling
            ? {
                animation: `notch-marquee ${cycle}s ease-in-out infinite`,
                ['--marquee-distance' as string]: `-${distance}px`,
              }
            : undefined
        }
      >
        {children}
      </span>
    </div>
  )
}
