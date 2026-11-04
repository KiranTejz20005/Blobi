import React, { useLayoutEffect, useRef, useState } from 'react'
import { motion, useReducedMotion } from 'motion/react'
import type { Lyrics } from '../../hooks/useLyrics'

/** The line you are on is carried to the middle with a settled, critically damped spring. */
const carry = { type: 'spring' as const, stiffness: 170, damping: 26 }

/** How far each line is from the one being sung decides how much of it you see. */
const emphasis = (distance: number) => (distance === 0 ? 1 : distance === 1 ? 0.5 : distance === 2 ? 0.32 : 0.2)

/** The index of the line being sung: the last one that has started. */
const activeLine = (lines: { t: number }[], position: number) => {
  let active = -1
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].t <= position + 0.2) active = i
    else break
  }
  return active
}

/**
 * The words of the song beside the player. Timed lyrics carry the current line to the
 * middle as it is sung, the way Apple Music does, with the lines around it receding; the
 * edges fade out so no line is cut off mid-letter. Untimed lyrics scroll on their own.
 */
export const LyricsPanel: React.FC<{ lyrics: Lyrics | null | undefined; position: number }> = ({ lyrics, position }) => {
  const calm = useReducedMotion()
  const box = useRef<HTMLDivElement>(null)
  const rows = useRef<(HTMLParagraphElement | null)[]>([])
  const [shift, setShift] = useState(0)
  const synced = lyrics?.synced ?? null
  const active = synced ? Math.max(0, activeLine(synced, position)) : 0

  // Wrapped lines differ in height, so the middle is measured, not assumed.
  useLayoutEffect(() => {
    const row = rows.current[active]
    const height = box.current?.clientHeight ?? 0
    if (row) setShift(height / 2 - (row.offsetTop + row.offsetHeight / 2))
  }, [active, synced])

  const fade = '[mask-image:linear-gradient(to_bottom,transparent,black_26%,black_74%,transparent)]'

  if (lyrics === undefined)
    return (
      <div className="flex h-full flex-col justify-center gap-3 px-1" role="status" aria-label="Loading lyrics">
        {[0.8, 0.55, 0.7].map((width, i) => (
          <motion.span
            key={i}
            className="block h-[10px] rounded-full bg-white/[0.14]"
            style={{ width: `${width * 100}%` }}
            animate={calm ? undefined : { opacity: [0.4, 1, 0.4] }}
            transition={{ duration: 1.4, repeat: Infinity, delay: i * 0.15, ease: 'easeInOut' }}
          />
        ))}
      </div>
    )

  if (lyrics === null)
    return (
      <motion.div className="grid h-full place-items-center text-center text-[12.5px] font-medium text-white/45" initial={{ opacity: 0 }} animate={{ opacity: 1 }}>
        No lyrics for this song
      </motion.div>
    )

  if (!synced)
    return (
      <div className={`h-full overflow-y-auto py-4 pr-1 [scrollbar-width:none] ${fade}`}>
        {lyrics.plain?.map((line, i) => (
          <p key={i} className={`text-[14px] font-semibold leading-snug text-white/70 ${line ? 'py-[3px]' : 'h-3'}`}>
            {line}
          </p>
        ))}
      </div>
    )

  return (
    <div ref={box} className={`relative h-full overflow-hidden ${fade}`} aria-label="Lyrics" role="region">
      <motion.div initial={false} animate={{ y: shift }} transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : carry}>
        {synced.map((line, i) => (
          <motion.p
            key={i}
            ref={(el) => {
              rows.current[i] = el
            }}
            initial={false}
            // The line being sung is full size and full white; the rest step back.
            animate={{ opacity: emphasis(Math.abs(i - active)), scale: i === active ? 1 : 0.93 }}
            transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : carry}
            style={{ transformOrigin: 'left center' }}
            className="py-[4px] text-[15px] font-semibold leading-[1.25] tracking-[-0.01em] text-white"
          >
            {line.text}
          </motion.p>
        ))}
      </motion.div>
    </div>
  )
}
