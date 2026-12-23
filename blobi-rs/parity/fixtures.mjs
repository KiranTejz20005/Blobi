// The sample data both renderers draw: `node fixtures.mjs` writes fixtures.json.
// Channel name -> the reply `window.bridge.invoke` gives. Nothing here is real user data.
import { writeFileSync } from 'node:fs'
import { deflateSync, crc32 } from 'node:zlib'
import { fileURLToPath } from 'node:url'

/** Tuesday 17 November 2026, 10:09:30 in Kolkata. Every clock in both renderers stands here. */
export const NOW = Date.UTC(2026, 10, 17, 4, 39, 30)
export const TIMEZONE = 'Asia/Kolkata'
const MIN = 60_000, HOUR = 60 * MIN, DAY = 24 * HOUR

/** A PNG data URL, coloured per pixel by `at(u, v)`. */
const png = (size, at) => {
  const raw = Buffer.alloc((size * 4 + 1) * size)
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) raw.set(at(x / size, y / size), y * (size * 4 + 1) + 1 + x * 4)
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data])
    const out = Buffer.alloc(body.length + 8)
    out.writeUInt32BE(data.length, 0)
    body.copy(out, 4)
    out.writeUInt32BE(crc32(body) >>> 0, body.length + 4)
    return out
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(size, 0); head.writeUInt32BE(size, 4); head.set([8, 6, 0, 0, 0], 8)
  const file = Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))])
  return `data:image/png;base64,${file.toString('base64')}`
}
const cover = png(128, (u, v) => [Math.round(230 - 90 * v), Math.round(90 + 70 * u), Math.round(70 + 120 * v), 255])
/** Black and white squares, as a pairing code has them. */
export const sampleCode = png(352, (u, v) => { const x = Math.floor(u * 22), y = Math.floor(v * 22), on = x > 0 && y > 0 && x < 21 && y < 21 && (x * 7 + y * 13 + x * y) % 5 < 2; return on ? [0, 0, 0, 255] : [255, 255, 255, 255] })
const icon = (r, g, b) => png(48, (u, v) => (Math.hypot(u - 0.5, v - 0.5) < 0.46 ? [r, g, b, 255] : [0, 0, 0, 0]))

const wave = (n, base, amp, k = 1) => Array.from({ length: n }, (_, i) => +(base + amp * Math.sin(i / 7 + k) + amp * 0.4 * Math.sin(i / 2.3 + k)).toFixed(4))
const dayKey = (ms) => new Date(ms + 5.5 * HOUR).toISOString().slice(0, 10)
/** Local midnight today. */
const TODAY = Date.UTC(2026, 10, 16, 18, 30)

const files = [
  { path: 'C:\\Sample\\Quarterly report.pdf', name: 'Quarterly report.pdf', isDir: false, icon: icon(220, 60, 50), thumb: null },
  { path: 'C:\\Sample\\Cover art.png', name: 'Cover art.png', isDir: false, icon: icon(60, 140, 230), thumb: cover },
  { path: 'C:\\Sample\\Designs', name: 'Designs', isDir: true, icon: icon(240, 190, 60), thumb: null },
]
const apps = [['Chrome', 66, 133, 244], ['Visual Studio Code', 30, 140, 210], ['Spotify', 30, 215, 96], ['Slack', 97, 31, 105], ['Figma', 242, 78, 30]].map(([name, ...c]) => ({ id: `sample.${name}`, name, icon: icon(...c) }))

export const fixtures = {
  now: NOW,
  timezone: TIMEZONE,
  store: {
    settings: { startOnBoot: false, showMenuBarStrip: false },
    todos: [
      { id: 't1', label: 'Review the launch checklist', done: false },
      { id: 't2', label: 'Reply to Maya about the icon set', done: false },
      { id: 't3', label: 'Book flights', done: true },
    ],
    reminders: [
      { id: 'r1', at: NOW + 21 * MIN, message: 'Stand-up' },
      { id: 'r2', at: NOW + 5 * HOUR, message: 'Call the printer' },
    ],
    notes: 'Colour tokens live in globals.css.\nAsk about the 6px sliver.',
    focusLog: [{ at: NOW - DAY, minutes: 50 }, { at: NOW - 2 * HOUR, minutes: 25 }, { at: NOW - HOUR, minutes: 25 }],
    shelf: [], pins: [], photo: null, aiConsent: true,
  },
  invoke: {
    'smtc:get': { sourceAppId: 'Spotify.exe', title: 'Paper Lanterns', artist: 'The Sample Set', album: 'Fixtures', isPlaying: true, position: 74, duration: 212, thumbnailUrl: cover },
    'ai:limits': [
      { name: 'Claude', limits: [{ label: 'SESSION', used: 41, resetsAt: new Date(NOW + 134 * MIN).toISOString() }, { label: 'WEEK', used: 59, resetsAt: new Date(NOW + 3 * DAY).toISOString() }] },
      { name: 'Codex', limits: [{ label: 'WEEK', used: 86, resetsAt: new Date(NOW + 2 * DAY).toISOString() }] },
    ],
    'usage:get': { cpu: 0.34, memory: 0.62, gpu: 18, cpuHistory: wave(30, 0.34, 0.14) },
    'battery:get': { level: 0.88, charging: false, supported: true },
    'privacy:get': { mic: false, camera: false, micApps: [], cameraApps: [], wifi: { name: 'Sample Wi-Fi', signal: 82 }, bluetooth: [{ name: 'WH-1000XM4', battery: 70 }, { name: 'MX Master', battery: 45 }] },
    'screentime:get': { installed: true, ms: 224 * MIN },
    'screentime:report': {
      week: [310, 205, 402, 288, 351, 120, 224].map((m, i) => ({ date: dayKey(NOW - (6 - i) * DAY), ms: m * MIN })),
      apps: [['Visual Studio Code', 96], ['Chrome', 61], ['Figma', 38], ['Slack', 17], ['Spotify', 12]].map(([name, m]) => ({ name, ms: m * MIN })),
      tracking: true,
    },
    'screentime:day': { date: dayKey(NOW), total: 224 * MIN, apps: [['Visual Studio Code', 96], ['Chrome', 61], ['Figma', 38], ['Slack', 17], ['Spotify', 12]].map(([name, m]) => ({ name, ms: m * MIN })), hours: Array.from({ length: 24 }, (_, h) => (h > 5 && h < 11 ? [40, 52, 58, 44, 30][h - 6] * MIN : 0)) },
    'screentime:icons': {},
    'weather:get': {
      code: 2, isDay: true, temp: 24, high: 29, low: 17, updatedAt: NOW - 6 * MIN, wind: { speed: 4.2, from: 240 }, humidity: 58, precip: 0.2,
      hours: Array.from({ length: 24 }, (_, i) => ({ at: NOW + (i + 1) * HOUR - 9.5 * MIN, temp: [25, 26, 28, 29, 29, 28, 26, 24, 22, 21, 20, 19][i % 12], code: [2, 1, 0, 0, 3, 61, 61, 3, 2, 1, 0, 0][i % 12], isDay: i < 8 || i > 20 })),
      days: Array.from({ length: 7 }, (_, i) => ({ at: TODAY + i * DAY + 12 * HOUR, high: [29, 30, 28, 26, 27, 29, 31][i], low: [17, 18, 18, 16, 15, 17, 19][i], code: [2, 0, 61, 63, 3, 1, 0][i] })),
    },
    'air:get': { aqi: 62, pm25: 17.4, pm10: 38, uv: 5.1, updatedAt: NOW - 4 * MIN },
    'events:get': { updatedAt: NOW, events: [
      { id: 'e1', title: 'Design review', start: NOW + 50.5 * MIN, end: NOW + 110.5 * MIN, allDay: false, location: 'Room 2' },
      { id: 'e2', title: 'Lunch with Sam', start: NOW + 170.5 * MIN, end: NOW + 230.5 * MIN, allDay: false },
      { id: 'e3', title: 'Release day', start: TODAY + DAY, end: TODAY + 2 * DAY, allDay: true },
    ] },
    'news:get': { updatedAt: NOW, items: ['Harbour bridge reopens after repairs', 'New survey maps the deep sea floor', 'Small towns bring back night trains', 'Museum finds a lost sketchbook', 'Rain expected through the weekend'].map((title, i) => ({ title, link: `https://example.com/${i}`, at: NOW - (i + 1) * 37 * MIN })) },
    'crypto:get': [['bitcoin', 'Bitcoin', 'BTC', 91234.5, 2.31], ['ethereum', 'Ethereum', 'ETH', 3120.42, -1.12], ['solana', 'Solana', 'SOL', 187.09, 0.45]].map(([id, name, symbol, price, change], i) => ({ id, name, symbol, price, change, trend: wave(168, price, price * 0.02, i) })),
    'network:get': { down: 5_400_000, up: 820_000 },
    'volume:get': { level: 0.46, muted: false },
    'brightness:get': 0.7,
    'system:stats': { memoryUsed: 0.62, uptimeSeconds: 187_400 },
    'system:disks': [{ name: 'C:', total: 1e12, free: 3.9e11 }, { name: 'D:', total: 2e12, free: 1.42e12 }],
    'downloads:get': [['Installer.exe', 84e6, 12], ['Invoice-1042.pdf', 212e3, 95], ['Photos.zip', 1.3e9, 1500]].map(([name, size, ago]) => ({ name, path: `C:\\Sample\\${name}`, size, at: NOW - ago * MIN })),
    'clipboard:list': [['npm run build', true, 2], ['https://example.com/spec', false, 9], ['The quick brown fox jumps over the lazy dog', false, 44]].map(([text, pinned, ago], i) => ({ id: `c${i}`, text, pinned, at: NOW - ago * MIN })),
    'notifications:list': [{ id: 'n1', app: 'Slack', title: 'Maya', body: 'The icons are ready for a look', at: NOW - 4 * MIN }, { id: 'n2', app: 'Calendar', title: 'Design review', body: 'Starts in one hour', at: NOW - 10 * MIN }],
    'agents:get': { connected: true, sessions: [] },
    'agents:transcript': [], 'agents:get-diffs': [],
    'runner:get': { runs: [], installed: true },
    'cursor:status': { installed: true, recent: ['C:\\Sample\\sample-app', 'C:\\Sample\\website'] },
    'github:get-pulse': {
      configured: true, login: 'sample', totalStars: 1284,
      myPRs: [['Add dark mode', 'success', false], ['Fix the tray icon', 'pending', true]].map(([title, ci, isDraft], i) => ({ id: `m${i}`, number: 41 + i, title, url: `https://example.com/pr/${i}`, repo: 'sample/app', isDraft, ci, updatedAt: new Date(NOW - (i + 1) * HOUR).toISOString() })),
      toReview: [{ id: 'v1', number: 7, title: 'Update the docs', url: 'https://example.com/pr/7', repo: 'sample/website', isDraft: false, ci: 'failure', updatedAt: new Date(NOW - 5 * HOUR).toISOString() }],
      mainBranchCI: { repo: 'sample/app', branch: 'main', state: 'success', commitSha: 'a1b2c3d' },
    },
    'github:get-activity': { configured: true, totalContributions: 946, days: Array.from({ length: 366 }, (_, i) => { const at = NOW - (365 - i) * DAY, count = (i * 7919) % 11 > 4 ? (i * 31) % 9 : 0; return { date: dayKey(at), count, level: Math.min(4, Math.ceil(count / 2)), weekday: new Date(at + 5.5 * HOUR).getUTCDay() } }) },
    'github:get-local-repo': { state: 'ready', repoName: 'sample-app', branch: 'dark-mode', clean: false, modifiedCount: 3, stagedCount: 1, untrackedCount: 2, ahead: 2, behind: 1, lastCommit: { hash: 'a1b2c3d', message: 'Move colours into tokens', relativeTime: '2 hours ago' } },
    'clipboard:get': ['npm run build', 'https://example.com/spec', 'The quick brown fox jumps over the lazy dog'],
    'github:has-token': false, 'github:get-repo-path': null,
    'apps:top': apps, 'apps:all': apps.map(({ id, name }) => ({ id, name })), 'apps:describe': apps,
    'files:describe': files, 'files:recent': files,
    'lyrics:get': { plain: null, synced: ['Paper lanterns on the water', 'Counting every little light', 'Hold the line until the morning', 'We will make it home tonight', 'Soft and slow, the river carries', 'All the names we used to know'].map((text, i) => ({ t: 60 + i * 6, text })) },
    'notch:tucked': false, 'notch:reserve-chrome': false, 'notch:get-hidden': false,
    'settings:start-on-boot': false,
    'shortcut:state': { label: 'Ctrl + Alt + Space', active: true, controlCenterLabel: 'Ctrl + Alt + H', controlCenterActive: true, hideNotchLabel: 'Ctrl + Alt + B', hideNotchActive: true },
    'update:get': { status: 'none', version: '1.2.0' },
    'app:is-store': false,
    'display:get-all': [{ id: '1', label: 'Sample Display (Primary - 1920×1080)', bounds: { x: 0, y: 0, width: 1920, height: 1080 }, workArea: { x: 0, y: 0, width: 1920, height: 1040 }, scaleFactor: 1, isPrimary: true }],
    'license:get-status': null, 'phone:get-info': null, 'phone:get-transfers': [],
  },
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  writeFileSync(new URL('./fixtures.json', import.meta.url), JSON.stringify(fixtures, null, 1) + '\n')
  console.log('wrote fixtures.json')
}
