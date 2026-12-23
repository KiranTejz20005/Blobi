import { describe, it } from 'node:test'
import assert from 'node:assert'
import { parseIcs } from '../shared/ics.ts'

const wrap = (...events: string[]) => `BEGIN:VCALENDAR\r\nVERSION:2.0\r\n${events.map((e) => `BEGIN:VEVENT\r\n${e}\r\nEND:VEVENT`).join('\r\n')}\r\nEND:VCALENDAR\r\n`

const T0 = Date.UTC(2030, 0, 1, 0, 0, 0)
const WEEK = 7 * 86_400_000

describe('ICS reader', () => {
  it('reads a UTC event with its title, location and length', () => {
    const ics = wrap('UID:a\r\nDTSTART:20300105T090000Z\r\nDTEND:20300105T100000Z\r\nSUMMARY:Standup\\, daily\r\nLOCATION:Room 4')
    const [e] = parseIcs(ics, T0, T0 + WEEK)
    assert.strictEqual(e.title, 'Standup, daily')
    assert.strictEqual(e.location, 'Room 4')
    assert.strictEqual(e.start, Date.UTC(2030, 0, 5, 9))
    assert.strictEqual(e.end - e.start, 3_600_000)
    assert.strictEqual(e.allDay, false)
  })

  it('reads an all-day date as local midnight, one day long', () => {
    const ics = wrap('UID:b\r\nDTSTART;VALUE=DATE:20300106\r\nSUMMARY:Holiday')
    const [e] = parseIcs(ics, T0, T0 + WEEK)
    assert.strictEqual(e.allDay, true)
    assert.strictEqual(e.start, new Date(2030, 0, 6).getTime())
    assert.strictEqual(e.end - e.start, 86_400_000)
  })

  it('turns a TZID start into the right instant', () => {
    // 09:00 in Tokyo (UTC+9, no daylight saving) is 00:00 UTC.
    const ics = wrap('UID:c\r\nDTSTART;TZID=Asia/Tokyo:20300105T090000\r\nDTEND;TZID=Asia/Tokyo:20300105T100000\r\nSUMMARY:Tokyo call')
    const [e] = parseIcs(ics, T0, T0 + WEEK)
    assert.strictEqual(e.start, Date.UTC(2030, 0, 5, 0))
  })

  it('handles a TZID across a daylight-saving change', () => {
    // 09:00 in New York is UTC-5 in January and UTC-4 in July.
    const winter = parseIcs(wrap('UID:w\r\nDTSTART;TZID=America/New_York:20300115T090000\r\nDTEND;TZID=America/New_York:20300115T100000\r\nSUMMARY:W'), T0, T0 + 60 * 86_400_000)[0]
    const summer = parseIcs(wrap('UID:s\r\nDTSTART;TZID=America/New_York:20300715T090000\r\nDTEND;TZID=America/New_York:20300715T100000\r\nSUMMARY:S'), Date.UTC(2030, 6, 1), Date.UTC(2030, 7, 1))[0]
    assert.strictEqual(winter.start, Date.UTC(2030, 0, 15, 14))
    assert.strictEqual(summer.start, Date.UTC(2030, 6, 15, 13))
  })

  it('expands a weekly rule with BYDAY, COUNT and EXDATE', () => {
    // Tue and Thu, six times, the second Tuesday skipped.
    const ics = wrap('UID:d\r\nDTSTART:20300101T100000Z\r\nDTEND:20300101T110000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=TU,TH;COUNT=6\r\nEXDATE:20300108T100000Z\r\nSUMMARY:Gym')
    const days = parseIcs(ics, T0, T0 + 8 * WEEK).map((e) => new Date(e.start).getUTCDate())
    // Six occurrences: Jan 1, 3, 8, 10, 15, 17. EXDATE removes the 8th but it still counts toward COUNT.
    assert.deepStrictEqual(days, [1, 3, 10, 15, 17])
  })

  it('stops a daily rule at UNTIL', () => {
    const ics = wrap('UID:e\r\nDTSTART:20300101T080000Z\r\nDTEND:20300101T083000Z\r\nRRULE:FREQ=DAILY;UNTIL=20300103T235959Z\r\nSUMMARY:Pills')
    assert.strictEqual(parseIcs(ics, T0, T0 + 10 * 86_400_000).length, 3)
  })

  it('lets an override replace the occurrence it names', () => {
    const series = 'UID:f\r\nDTSTART:20300101T100000Z\r\nDTEND:20300101T110000Z\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:Sync'
    const moved = 'UID:f\r\nRECURRENCE-ID:20300102T100000Z\r\nDTSTART:20300102T150000Z\r\nDTEND:20300102T160000Z\r\nSUMMARY:Sync (moved)'
    const events = parseIcs(wrap(series, moved), T0, T0 + 7 * 86_400_000)
    assert.strictEqual(events.length, 3)
    assert.ok(events.some((e) => e.title === 'Sync (moved)' && e.start === Date.UTC(2030, 0, 2, 15)))
    assert.ok(!events.some((e) => e.title === 'Sync' && e.start === Date.UTC(2030, 0, 2, 10)))
  })

  it('leaves out cancelled events and events outside the window', () => {
    const ics = wrap('UID:g\r\nDTSTART:20300105T090000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:Gone', 'UID:h\r\nDTSTART:20310105T090000Z\r\nSUMMARY:Far')
    assert.strictEqual(parseIcs(ics, T0, T0 + WEEK).length, 0)
  })

  it('unfolds long lines and sorts soonest first', () => {
    const ics = wrap('UID:i\r\nDTSTART:20300106T090000Z\r\nSUMMARY:Second', 'UID:j\r\nDTSTART:20300105T090000Z\r\nSUMMARY:A very long title that the\r\n  calendar folded onto a second line')
    const events = parseIcs(ics, T0, T0 + WEEK)
    assert.deepStrictEqual(events.map((e) => e.start), [Date.UTC(2030, 0, 5, 9), Date.UTC(2030, 0, 6, 9)])
    assert.strictEqual(events[0].title, 'A very long title that the calendar folded onto a second line')
  })

  it('cannot be run away with by an endless rule', () => {
    const ics = wrap('UID:k\r\nDTSTART:20300101T000000Z\r\nRRULE:FREQ=DAILY\r\nSUMMARY:Forever')
    assert.ok(parseIcs(ics, T0, T0 + 3650 * 86_400_000).length <= 400)
  })
})
