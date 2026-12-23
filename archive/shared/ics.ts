/**
 * A small iCalendar (.ics) reader for the Events widget: the events that fall
 * in a window, with the common repeat rules expanded. It reads a private
 * calendar link (Google, Outlook and iCloud all publish one), so there is no
 * sign-in. Pure: no network, no Electron, so it is tested on its own.
 *
 * Handled: UTC (Z), floating and TZID start times, all-day dates, DTEND or
 * DURATION, RRULE with FREQ DAILY/WEEKLY/MONTHLY/YEARLY, INTERVAL, COUNT, UNTIL
 * and BYDAY (weekly), EXDATE, and RECURRENCE-ID overrides. Not handled: BYSETPOS
 * and friends; such a rule repeats by its plain FREQ.
 */

export interface CalEvent {
  /** Unique per occurrence. */
  id: string
  title: string
  /** Ms since the epoch. For an all-day event, local midnight. */
  start: number
  end: number
  allDay: boolean
  location?: string
}

const DAY = 86_400_000
/** A runaway rule (every second, forever) cannot hang the notch. */
const MAX_OCCURRENCES = 2000
const MAX_EVENTS = 400

interface Prop {
  name: string
  params: Record<string, string>
  value: string
}

/** Lines joined where the format folded them (a line that starts with a space continues the last). */
const unfold = (text: string) => text.replace(/\r?\n[ \t]/g, '').split(/\r?\n/)

const parseProp = (line: string): Prop | null => {
  // The first colon outside a quoted parameter splits the name and parameters from the value.
  let quoted = false
  let colon = -1
  for (let i = 0; i < line.length; i++) {
    if (line[i] === '"') quoted = !quoted
    else if (line[i] === ':' && !quoted) {
      colon = i
      break
    }
  }
  if (colon < 1) return null
  const [name, ...rest] = line.slice(0, colon).split(';')
  const params: Record<string, string> = {}
  for (const part of rest) {
    const eq = part.indexOf('=')
    if (eq > 0) params[part.slice(0, eq).toUpperCase()] = part.slice(eq + 1).replace(/^"|"$/g, '')
  }
  return { name: name.toUpperCase(), params, value: line.slice(colon + 1) }
}

const unescapeText = (value: string) => value.replace(/\\n/gi, ' ').replace(/\\([,;\\])/g, '$1').trim()

/** The UTC time for a wall-clock time in an IANA zone, found by asking Intl what the zone's offset was then. */
const zonedToUtc = (y: number, mo: number, d: number, h: number, mi: number, s: number, zone: string): number => {
  const guess = Date.UTC(y, mo - 1, d, h, mi, s)
  try {
    const parts = new Intl.DateTimeFormat('en-US', { timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric' }).formatToParts(new Date(guess))
    const get = (t: string) => Number(parts.find((p) => p.type === t)?.value ?? 0)
    const shown = Date.UTC(get('year'), get('month') - 1, get('day'), get('hour'), get('minute'), get('second'))
    // `shown` is what the zone's clock read at `guess`; the difference is the offset.
    const first = guess - (shown - guess)
    // One more pass, for a time near a daylight-saving change.
    const again = new Intl.DateTimeFormat('en-US', { timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric' }).formatToParts(new Date(first))
    const get2 = (t: string) => Number(again.find((p) => p.type === t)?.value ?? 0)
    const shown2 = Date.UTC(get2('year'), get2('month') - 1, get2('day'), get2('hour'), get2('minute'), get2('second'))
    return first - (shown2 - Date.UTC(y, mo - 1, d, h, mi, s))
  } catch {
    // A zone name Intl does not know (a Windows one, say): read it as local time.
    return new Date(y, mo - 1, d, h, mi, s).getTime()
  }
}

/** A DTSTART/DTEND/EXDATE value as ms, and whether it was a bare date. */
const parseDate = (prop: Prop): { at: number; allDay: boolean } | null => {
  const m = /^(\d{4})(\d{2})(\d{2})(?:T(\d{2})(\d{2})(\d{2})?(Z)?)?$/.exec(prop.value.trim())
  if (!m) return null
  const [y, mo, d] = [Number(m[1]), Number(m[2]), Number(m[3])]
  if (m[4] === undefined) return { at: new Date(y, mo - 1, d).getTime(), allDay: true }
  const [h, mi, s] = [Number(m[4]), Number(m[5]), Number(m[6] ?? 0)]
  if (m[7]) return { at: Date.UTC(y, mo - 1, d, h, mi, s), allDay: false }
  const zone = prop.params.TZID
  return { at: zone ? zonedToUtc(y, mo, d, h, mi, s, zone) : new Date(y, mo - 1, d, h, mi, s).getTime(), allDay: false }
}

const parseDuration = (value: string): number | null => {
  const m = /^([+-])?P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$/.exec(value.trim())
  if (!m) return null
  const sign = m[1] === '-' ? -1 : 1
  return sign * (Number(m[2] ?? 0) * 7 * DAY + Number(m[3] ?? 0) * DAY + Number(m[4] ?? 0) * 3_600_000 + Number(m[5] ?? 0) * 60_000 + Number(m[6] ?? 0) * 1000)
}

const WEEKDAYS = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA']

interface Rule {
  freq: 'DAILY' | 'WEEKLY' | 'MONTHLY' | 'YEARLY'
  interval: number
  count?: number
  until?: number
  byDay: number[]
}

const parseRule = (value: string): Rule | null => {
  const map = Object.fromEntries(value.split(';').map((part) => part.split('=') as [string, string]))
  if (!['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY'].includes(map.FREQ)) return null
  const until = map.UNTIL ? parseDate({ name: 'UNTIL', params: {}, value: map.UNTIL }) : null
  return {
    freq: map.FREQ as Rule['freq'],
    interval: Math.max(1, Number(map.INTERVAL ?? 1) || 1),
    count: map.COUNT ? Number(map.COUNT) : undefined,
    // An UNTIL that is a bare date runs to the end of that day.
    until: until ? (until.allDay ? until.at + DAY - 1 : until.at) : undefined,
    byDay: (map.BYDAY ?? '')
      .split(',')
      .map((d) => WEEKDAYS.indexOf(d.replace(/^[+-]?\d+/, '')))
      .filter((d) => d >= 0),
  }
}

/** Each start time of a repeating event that falls at or before `to`, in order. */
function* occurrences(start: number, allDay: boolean, rule: Rule, to: number): Generator<number> {
  const first = new Date(start)
  const shift = (base: Date, days: number) => {
    // Calendar days, not 24-hour blocks: a 9:00 meeting stays at 9:00 across a clock change.
    const next = new Date(base)
    next.setDate(next.getDate() + days)
    return next.getTime()
  }
  let emitted = 0
  let guard = 0
  const stop = (at: number) => at > to || (rule.until !== undefined && at > rule.until) || (rule.count !== undefined && emitted >= rule.count) || ++guard > MAX_OCCURRENCES

  if (rule.freq === 'DAILY') {
    for (let i = 0; ; i++) {
      const at = shift(first, i * rule.interval)
      if (stop(at)) return
      emitted++
      yield at
    }
  } else if (rule.freq === 'WEEKLY') {
    const days = rule.byDay.length ? rule.byDay : [first.getDay()]
    // Walk week by week from the week the event starts in.
    const weekStart = new Date(first)
    weekStart.setDate(first.getDate() - first.getDay())
    for (let week = 0; ; week++) {
      for (const day of [...days].sort((a, b) => a - b)) {
        const at = shift(new Date(weekStart.getTime()), week * 7 * rule.interval + day)
        const dated = new Date(at)
        // Keep the original time of day.
        dated.setHours(first.getHours(), first.getMinutes(), first.getSeconds(), 0)
        const when = dated.getTime()
        if (when < start) continue
        if (stop(when)) return
        emitted++
        yield when
      }
      if (stop(shift(weekStart, (week + 1) * 7 * rule.interval))) return
    }
  } else if (rule.freq === 'MONTHLY') {
    for (let i = 0; ; i++) {
      const next = new Date(first)
      next.setMonth(first.getMonth() + i * rule.interval, first.getDate())
      // A 31st that the month lacks is skipped, as the format says.
      if (next.getDate() !== first.getDate()) {
        if (stop(next.getTime())) return
        continue
      }
      if (stop(next.getTime())) return
      emitted++
      yield next.getTime()
    }
  } else {
    for (let i = 0; ; i++) {
      const next = new Date(first)
      next.setFullYear(first.getFullYear() + i * rule.interval)
      if (stop(next.getTime())) return
      emitted++
      yield next.getTime()
    }
  }
  void allDay
}

/** The events in `text` that overlap [from, to], soonest first. */
export function parseIcs(text: string, from: number, to: number): CalEvent[] {
  const lines = unfold(text)
  const blocks: Prop[][] = []
  let current: Prop[] | null = null
  for (const line of lines) {
    if (line === 'BEGIN:VEVENT') current = []
    else if (line === 'END:VEVENT') {
      if (current) blocks.push(current)
      current = null
    } else if (current) {
      const prop = parseProp(line)
      if (prop) current.push(prop)
    }
  }

  // Overrides ("this one moved") replace the generated occurrence they name.
  const overridden = new Set<string>()
  for (const block of blocks) {
    const uid = block.find((p) => p.name === 'UID')?.value
    const rid = block.find((p) => p.name === 'RECURRENCE-ID')
    const at = rid ? parseDate(rid) : null
    if (uid && at) overridden.add(`${uid}@${at.at}`)
  }

  const events: CalEvent[] = []
  for (const block of blocks) {
    const get = (name: string) => block.find((p) => p.name === name)
    const startProp = get('DTSTART')
    const start = startProp ? parseDate(startProp) : null
    if (!start) continue
    if (get('STATUS')?.value.toUpperCase() === 'CANCELLED') continue

    const endProp = get('DTEND')
    const end = endProp ? parseDate(endProp) : null
    const duration = get('DURATION') ? parseDuration(get('DURATION')!.value) : null
    const length = end ? end.at - start.at : duration ?? (start.allDay ? DAY : 0)

    const uid = get('UID')?.value ?? `${start.at}`
    const title = unescapeText(get('SUMMARY')?.value ?? '') || 'Untitled'
    const location = unescapeText(get('LOCATION')?.value ?? '') || undefined
    const isOverride = Boolean(get('RECURRENCE-ID'))
    const rule = get('RRULE') && !isOverride ? parseRule(get('RRULE')!.value) : null
    const skipped = new Set(
      block
        .filter((p) => p.name === 'EXDATE')
        .flatMap((p) => p.value.split(',').map((v) => parseDate({ ...p, value: v })?.at))
        .filter((v): v is number => v !== undefined),
    )

    const starts = rule ? occurrences(start.at, start.allDay, rule, to) : [start.at][Symbol.iterator]()
    for (const at of starts) {
      if (skipped.has(at) || overridden.has(`${uid}@${at}`)) continue
      const endAt = at + length
      // Overlaps the window; a zero-length event counts at its instant.
      if (endAt < from || at > to) continue
      if (endAt === from && length > 0) continue
      events.push({ id: `${uid}@${at}`, title, start: at, end: endAt, allDay: start.allDay, location })
      if (events.length >= MAX_EVENTS) break
    }
  }
  return events.sort((a, b) => a.start - b.start || a.title.localeCompare(b.title)).slice(0, MAX_EVENTS)
}
