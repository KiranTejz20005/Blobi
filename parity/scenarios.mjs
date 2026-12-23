// What to photograph. `settings` merges over the fixture's; `invoke` replaces replies by channel.
// `steps` run in the page: {hover}, {click: aria-label or CSS}, {emit: [channel, ...args]}, {wait: ms}, {type: [aria-label, text]}, {js}.
// {tap: words} says which words a {js} step presses, for the native views. {point: [x, y]} moves the pointer there. `flat` takes the cards out of
// Chrome's layers, which it often puts between two pixels, half a pixel off and blurred. `still` moves the page's time on by hand, so that what never
// rests is caught at the same moment every time; `now` is another time of day, `scale` a sharper picture,
// and `clip` [x, y, width, height] a part of it. `seed` is the luck the mech had in the original, for the native views.
import { fixtures, NOW, sampleCode } from './fixtures.mjs'

const AGENT = { id: 's1', source: 'claude', name: 'sample-app', title: 'Add dark mode to the settings page', cwd: 'C:\\Sample\\sample-app', state: 'working', detail: 'Editing theme.ts', updated: 0, pending: null, git: { branch: 'dark-mode', changed: 3, files: ['theme.ts', 'app.css', 'index.tsx'] } }
const ASKING = { ...AGENT, state: 'waiting', detail: 'Wants to run a command', pending: { id: 'p1', tool: 'Bash', summary: 'npm run build' } }
const quiet = { 'smtc:get': null }
const open = [{ hover: true }]
const rightClick = (x, y) => ({ rightClick: [x, y], js: `() => document.elementFromPoint(${x}, ${y}).dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }))` })
const tab = (label) => [...open, { click: label }]

/** Every widget at `size` (native where it does not offer it), each photographed alone as widget-<id>-<size>. */
const each = (size) => ({ steps: tab('Widgets'), settings: { showAgents: true, weatherPlace: { name: 'Pune', lat: 18.52, lon: 73.86 }, widgetSizes: Object.fromEntries(sizes.filter(([, all]) => all.includes(size)).map(([id]) => [id, size])) }, invoke: { 'agents:get': { connected: true, sessions: [AGENT] } }, each: size })
const extra = { clock: 'ML', calendar: 'SL', weather: 'SL', system: 'ML', batteries: 'ML', storage: 'ML', notes: 'ML', events: 'SL', githubgraph: 'L', air: 'M', sun: 'M', crypto: 'SL', news: 'L', focusstats: 'ML', habits: 'SL', water: 'M', timer: 'BL', stopwatch: 'BL', nextup: 'B', tip: 'S', week: 'B', quickapps: 'SB' }
const sizes = Object.entries(extra).map(([id, more]) => [id, [...more]])
// Other states of the widgets: like a size, each is photographed as widget-<id>-<state>. The steps after the
// tab is open are played in both; there `press` is a button of the widget itself and `later` moves the time of day on.
const developing = { github: ['unset', 'fail', 'busy'], githubgraph: ['unset', 'fail'], gitrepo: ['unset', 'fail', 'busy'], agents: ['unset', 'fail', 'busy'], claudetasks: ['unset', 'busy'], cursor: ['unset', 'fail'], downloads: ['unset', 'busy'], clipboard: ['unset'], crypto: ['unset', 'fail', 'failS'], news: ['fail', 'busy', 'busyL'] }
// The widgets of every day: used for a while, and with nothing in them.
const kept = { nowplaying: ['kept', 'bare'], habits: ['kept', 'keptS', 'keptL'], water: ['kept', 'keptM'], notes: ['bare', 'bareL'], focusstats: ['bare', 'bareM', 'bareL'], quickapps: ['bare', 'bareS', 'bareB'] }
const states = { ...developing, ...kept, calendar: ['ics', 'icsS', 'icsL', 'empty', 'emptyL'], agenda: ['ics', 'empty'], events: ['ics', 'icsS', 'icsL', 'empty', 'emptyS', 'emptyL'], nextup: ['ics', 'icsB', 'empty', 'emptyB'], countdown: ['ics', 'late'], reminders: ['empty', 'late'], tasks: ['empty', 'late'], ...Object.fromEntries(['timer', 'stopwatch'].map((id) => [id, ['run', 'stop', 'done'].flatMap((s) => [s, `${s}B`, `${s}L`]).filter((s) => id === 'timer' || !s.startsWith('done'))])), weather: ['none', 'odd', 'night', 'nightS', 'nightL'], wind: ['none', 'night'], air: ['none', 'noneM', 'odd', 'night', 'nightM'], sun: ['none', 'noneM', 'odd', 'night', 'nightM'], batteries: ['none', 'noneM', 'noneL', 'odd', 'oddM', 'oddL', 'night'], system: ['none', 'noneM', 'noneL'], storage: ['none', 'noneM', 'noneL', 'odd', 'oddM', 'oddL'], screen: ['none'], screenweek: ['none', 'odd'], network: ['none', 'odd'], volume: ['none', 'odd'], brightness: ['none'], toggles: ['none'] }
export const extraSizes = Object.fromEntries([...new Set([...Object.keys(extra), ...Object.keys(states)])].map((id) => [id, [...(extra[id] ?? ''), ...(states[id] ?? [])]]))
const state = (name, { settings, steps = () => [], ...more }) => Object.fromEntries(['', 'S', 'B', 'M', 'L'].filter((size) => Object.values(states).some((all) => all.includes(name + size))).map((size) => {
  const base = each(size || 'native')
  return [`each-${name}${size}`, { ...base, ...more, settings: { ...base.settings, ...settings }, steps: [...base.steps, ...steps(size)], each: name + size }]
}))
const later = (ms) => ({ later: ms, js: `() => { const now = Date.now() + ${ms}; Date.now = () => now }` })
/** Pressed by its words (the timer) or its title (the stopwatch), since other widgets have a Pause and a Start too. */
const press = (of, label) => ({ of, press: label, js: `() => [...document.querySelectorAll('button')].find((b) => ${of === 'timer' ? '!b.title && b.textContent.trim()' : 'b.title'} === '${label}').click()` })
const ICS = { icsUrl: 'https://example.com/basic.ics', countdownLabel: 'Launch', countdownDate: '2026-12-24' }
const begun = (start) => [{ wait: 900 }, press('timer', start), press('stopwatch', 'Start'), later(61_230), press('stopwatch', 'Lap'), later(48_070), press('stopwatch', 'Lap'), later(372_450), press('stopwatch', 'Lap'), later(5_560), { wait: 600 }]
const timed = (name, ...more) => state(name, { steps: (size) => [...begun(size === 'B' ? 'Start' : 'Start Timer'), ...more] })
const FEED = { newsFeed: 'https://feeds.bbci.co.uk/news/world/rss.xml' }
const run = (id, name, state, more) => ({ id, name, cwd: `C:\\Sample\\${name}`, state, sessionId: null, activity: '', answer: '', updated: NOW, ...more })
const developer = () => ({
  ...state('unset', { settings: { cryptoCoins: [] }, invoke: {
    'github:get-pulse': { ...fixtures.invoke['github:get-pulse'], configured: false }, 'github:get-activity': { configured: false, totalContributions: 0, days: [] }, 'github:get-local-repo': { state: 'unset', repoName: '', branch: '', clean: false, modifiedCount: 0, stagedCount: 0, untrackedCount: 0, ahead: 0, behind: 0, lastCommit: null },
    'agents:get': { connected: false, sessions: [] }, 'runner:get': { runs: [], installed: false }, 'cursor:status': { installed: false, recent: [] }, 'downloads:get': [], 'clipboard:get': [],
  } }),
  // What cannot be reached or read.
  ...state('fail', { settings: FEED, invoke: {
    'github:get-pulse': { ...fixtures.invoke['github:get-pulse'], failed: true }, 'github:get-activity': { ...fixtures.invoke['github:get-activity'], failed: true }, 'github:get-local-repo': { ...fixtures.invoke['github:get-local-repo'], state: 'not-a-repo' },
    'agents:get': { connected: true, sessions: [] }, 'cursor:status': { installed: true, recent: [] }, 'crypto:get': null, 'news:get': null,
  } }),
  // One that asks would open the notch on its question, so it starts to ask once the tab is open.
  ...state('busy', { settings: FEED, steps: () => [{ wait: 600 }, { emit: ['agents:update', [ASKING, { ...AGENT, id: 's2', source: 'codex', title: '', name: 'website', state: 'done', detail: '', git: null }]] }], invoke: {
    'github:get-pulse': { configured: true, login: null, totalStars: 0, myPRs: [], toReview: [], mainBranchCI: { repo: '', branch: 'release/2026-winter', state: 'failure', commitSha: '' } },
    'github:get-local-repo': { state: 'ready', repoName: 'website-with-a-long-name', branch: 'feature/a-very-long-branch', clean: true, modifiedCount: 0, stagedCount: 0, untrackedCount: 0, ahead: 0, behind: 12, lastCommit: null },
    ...agents(AGENT),
    'runner:get': { installed: true, runs: [run('r1', 'sample-app', 'running', { activity: 'Editing theme.ts' }), run('r2', 'website', 'done', { sessionId: 'x1', answer: 'The docs now cover the new settings page, and I fixed two broken links on the way. The build passes and nothing else changed, apart from the date at the foot of every page.' })] },
    'downloads:get': [{ name: 'Holiday video.mp4.crdownload', path: 'C:\\Sample\\v', size: 5e6, at: NOW, active: true }, ...fixtures.invoke['downloads:get']],
    'news:get': { ...fixtures.invoke['news:get'], items: fixtures.invoke['news:get'].items.map((item, i) => (i === 1 ? { ...item, title: `${item.title}, and what lives on it surprises even those who have looked for it all their lives` } : { ...item, source: 'BBC World' })) },
  } }),
})
const planning = () => ({
  ...state('ics', { settings: ICS }),
  ...state('empty', { settings: { icsUrl: ICS.icsUrl }, store: { reminders: [], todos: [] }, invoke: { 'events:get': { updatedAt: NOW, events: [] } } }),
  ...state('late', {
    settings: { countdownLabel: '', countdownDate: '2026-11-17' },
    store: { reminders: [{ id: 'r1', at: NOW + 60_000, message: 'Send the invoice to the printer before they close for lunch' }, { id: 'r2', at: NOW + 86_400_000, message: '' }, { id: 'r3', at: NOW + 4 * 86_400_000, message: 'Water the plants' }], todos: [{ id: 't3', label: 'Book flights', done: true }] },
  }),
  ...timed('run'),
  ...timed('stop', press('timer', 'Pause'), press('stopwatch', 'Stop')),
  // On the tab with the big timer the notch stays as it is when the time is up.
  ...timed('done', { click: 'Focus & tasks' }, { wait: 900 }, later(26 * 60_000), { wait: 600 }, { click: 'Widgets' }),
})

const lately = (...ago) => ago.map((n) => new Date(NOW - n * 86_400_000).toISOString().slice(0, 10))
const everydays = () => ({
  ...state('kept', {
    store: { habits: [{ id: 'h1', name: 'Read ten pages', days: lately(0, 1, 2, 3, 5) }, { id: 'h2', name: 'Stretch', days: lately(1, 2) }, { id: 'h3', name: 'Practise the piano for half an hour', days: lately(0) }, { id: 'h4', name: 'Walk', days: [] }], water: { day: lately(0)[0], count: 9 } },
    invoke: { 'smtc:get': { ...fixtures.invoke['smtc:get'], title: 'A much longer title than the bar has any room for', isPlaying: false, thumbnailUrl: null } },
  }),
  ...state('bare', { store: { notes: '', focusLog: [] }, invoke: { 'smtc:get': null, 'apps:top': [] } }),
})

// The device and weather widgets: nothing to read, readings that ask for another look, and a clear night far north.
const LATE = Date.UTC(2026, 10, 17, 17, 9, 30)
const telemetry = () => ({
  ...state('none', { settings: { weatherPlace: null }, invoke: { 'usage:get': null, 'system:stats': null, 'system:disks': null, 'network:get': null, 'volume:get': null, 'brightness:get': null, 'screentime:get': { installed: true, ms: 0 }, 'screentime:report': { week: [], apps: [], tracking: false }, 'battery:get': { level: 1, charging: true, supported: false }, 'privacy:get': { mic: false, camera: false, micApps: [], cameraApps: [], wifi: null, bluetooth: [] } } }),
  ...state('odd', {
    settings: { weatherPlace: { name: 'Longyearbyen, Svalbard', lat: 78.22, lon: 15.65 } },
    invoke: {
      'weather:get': null, 'air:get': null, 'network:get': { down: 640, up: 12_400_000 }, 'volume:get': { level: 0.3, muted: true },
      'battery:get': { level: 0.15, charging: true, supported: true }, 'privacy:get': { ...fixtures.invoke['privacy:get'], bluetooth: [{ name: 'WH-1000XM4', battery: 12 }, { name: 'Keyboard', battery: null }] },
      'system:disks': [{ name: 'C:', total: 5e11, free: 2.1e10 }, { name: 'D:', total: 2e12, free: 1.42e12 }, { name: 'E:', total: 6.4e10, free: 6.4e10 }],
      'screentime:report': { ...fixtures.invoke['screentime:report'], week: fixtures.invoke['screentime:report'].week.map((d, i) => (i > 3 ? { ...d, ms: 0 } : d)), apps: [] },
    },
  }),
  ...state('night', {
    now: LATE, store: { reminders: [] },
    settings: { tempUnit: 'f', weatherPlace: { name: 'Reykjavik, Iceland', lat: 64.15, lon: -21.94 } },
    invoke: {
      'weather:get': { ...fixtures.invoke['weather:get'], updatedAt: LATE - 200 * 60_000, wind: { speed: 11.6, from: 45 }, humidity: null, precip: null, hours: [75, 2, 45, 95, 0, 80].map((code, i) => ({ at: LATE + (i + 1) * 3_600_000 - 9.5 * 60_000, temp: [-1, 0, -4, 1, 2, -2][i], code, isDay: false })), days: fixtures.invoke['weather:get'].days.map((d, i) => ({ ...d, high: 3, low: 3, code: [75, 2, 45, 95, 53, 85, 1][i] })) },
      'air:get': { aqi: 164, pm25: 81.2, pm10: null, uv: null, updatedAt: LATE },
      'battery:get': { level: 0.09, charging: false, supported: true }, 'privacy:get': { ...fixtures.invoke['privacy:get'], bluetooth: [] },
    },
  }),
})

// The chats, questions and moments of the panels.
const at = (minutes) => NOW - minutes * 60_000
const line = (kind, text, origLine, newLine) => ({ kind, text, origLine, newLine })
const DIFFS = [
  { id: 'd1', sessionId: 's1', path: 'C:\\Sample\\sample-app\\src\\theme.ts', fileName: 'theme.ts', added: 4, removed: 2, tooLarge: false, isNewFile: false, timestamp: at(3), hunks: [
    { origStart: 1, newStart: 1, lines: [line('context', "import { load } from './store'", 1, 1), line('context', '', 2, 2), line('removed', "export const theme = 'light'", 3, -1), line('added', "export const theme = load('theme') ?? 'dark'", -1, 3), line('added', 'export const themes = { light, dark, system, highContrastLight, highContrastDark, sepia, midnight }', -1, 4)] },
    { origStart: 18, newStart: 19, lines: [line('context', '  root.dataset.theme = theme', 18, 19), line('removed', "  root.style.colorScheme = 'light'", 19, -1), line('added', '  root.style.colorScheme = theme', -1, 20), line('added', "  save('theme', theme)", -1, 21), line('context', '}', 20, 22)] },
  ] },
  { id: 'd2', sessionId: 's1', path: 'C:\\Sample\\sample-app\\src\\app.css', fileName: 'app.css', added: 12, removed: 0, tooLarge: true, isNewFile: false, timestamp: at(2), hunks: [] },
]
const CHAT = [
  { id: 'm1', role: 'user', text: 'Add dark mode to the settings page', timestamp: at(9) },
  { id: 'm2', role: 'tool', text: 'Bash: ls src', timestamp: at(8) },
  { id: 'm3', role: 'assistant', text: '## Plan\nThe theme lives in `theme.ts`. I will make it **remember** what was *chosen*:\n\n- Read the saved theme\n- Write it back when it changes, see [the docs](https://example.com)\n\n```ts\nexport const theme = load(\'theme\') ?? \'dark\'\n```', timestamp: at(7) },
  { id: 'm4', role: 'tool', text: 'Edited theme.ts', timestamp: at(3) },
  { id: 'm5', role: 'tool', text: 'Bash: npm run build -- --mode production', timestamp: at(2) },
]
const PROSE = '# Done\nEverything builds.\n\n1. Open **Settings**\n2. Pick a theme\n\n> The old value is kept.\n\n---\n\n### Next\nTry it in the other window too, since both of them read the same `theme.ts` file and this line is long enough to wrap. Then run `npm run build -- --mode production --report` once more.'
const CHOICES = [{ question: 'Which theme should be the default on a new install?', header: 'Theme', multiSelect: false, options: [['Follow Windows', 'Whatever the system uses'], ['Dark', ''], ['Light', ''], ['Ask on first start', 'A small dialog']].map(([label, description]) => ({ label, description })) }]
const QUESTION = { ...AGENT, state: 'waiting', detail: 'Has a question', pending: { id: 'q1', tool: 'AskUserQuestion', summary: '', questions: CHOICES } }
const OTHER = { ...AGENT, id: 's2', source: 'codex', name: 'website', title: 'Update the docs', git: null }
const agents = (...sessions) => ({ 'agents:get': { connected: true, sessions } })
// A session that asks opens the notch on its question, so it starts to ask once the notch is open.
const chat = (sessions, transcript, more = {}) => ({ steps: [...open, { emit: ['agents:update', sessions] }, { wait: 100 }, { click: 'Agent chat' }], settings: { showAgents: true }, invoke: { ...agents(AGENT), 'agents:transcript': transcript, 'agents:get-diffs': DIFFS, ...more } })
const SHOT = { ...fixtures.invoke['files:describe'][1], path: 'C:\\Sample\\Screenshot 2026-11-17 100930.png', name: 'Screenshot 2026-11-17 100930.png', icon: null }
const caught = { invoke: { ...quiet, 'files:describe': [SHOT] }, steps: [{ emit: ['screenshot:new', SHOT.path] }], settle: 1600 }
/** A recogniser that hears only what it is told, and a voice that keeps one level. */
const listen = (heard) => ({ invoke: quiet, settle: 900, steps: [
  { js: () => { Math.sin = () => 0; Math.random = () => 0.5; window.SpeechRecognition = class { constructor() { window.__heard = (text) => this.onresult({ results: [Object.assign([{ transcript: text }], { isFinal: true })] }) } start() {} stop() {} abort() {} } } },
  { emit: ['flow:toggle'] }, { emit: ['flow:level', 0.45] }, { wait: 300 }, ...(heard ? [{ js: `() => window.__heard(${JSON.stringify(heard)})` }, { emit: ['flow:heard', { text: heard, final: true }] }] : []),
] })

// The settings window, on one of its pages. `Home` is the first.
const page = (name, more = {}) => ({ page: 'settings', viewport: [980, 900], ...more, steps: [{ click: name }, { wait: 500 }, ...(more.steps ?? [])] })
const PHONE = { enabled: true, url: 'http://192.168.1.20:41870/?t=sample-token', ip: '192.168.1.20', port: 41870, token: 'sample-token', qrDataUrl: sampleCode, clientCount: 1, globalSharing: false, publicUrl: null, publicQrDataUrl: null, tunnelProvider: null }
const PUBLIC = { ...PHONE, clientCount: 0, globalSharing: true, publicUrl: 'https://sample-words-here.example.com/?t=sample-token', publicQrDataUrl: sampleCode, tunnelProvider: 'cloudflare' }
const DROPS = [['IMG_2041.jpg', 3_480_000, 'image/jpeg', 'mobile', 4], ['Clip 07.mp4', 1_290_000_000, 'video/mp4', 'mobile', 32], ['Quarterly report with a rather long name.pdf', 212_400, 'application/pdf', 'laptop', 95], ['Voice memo.m4a', 900, 'audio/mp4', 'mobile', 140], ['notes.txt', 0, '', 'laptop', 300]].map(([name, size, mimeType, sender, ago], i) => ({ id: `d${i}`, name, size, mimeType, sender, timestamp: at(ago), downloadUrl: '', ...(i !== 3 && { filePath: `C:\\Sample\\${name}` }) }))
const phone = (info, ...steps) => page('Phone Remote', { invoke: { 'phone:get-info': info, 'phone:get-transfers': DROPS }, steps })
const SCREENS = ['1', '2', '3', '4'].map((id, i) => ({ ...fixtures.invoke['display:get-all'][0], id, isPrimary: i === 0 }))

// ---- the companions
const PALS = ['mochi', 'bun', 'pip', 'toasty', 'jelly', 'cloudy', 'boba', 'pengu', 'waffle', 'mech']
const pal = (avatar, more = {}) => ({ id: 'primary', name: 'Mochi', avatar, x: 200, y: 200, isDocked: false, tasks: [], comments: [], createdAt: 0, updatedAt: 0, ...more })
const HELD = pal('mochi', {
  tasks: [{ id: 'a', title: 'Water the plants', done: true, createdAt: 0 }, { id: 'b', title: 'Send the invoice to the printer before Friday, with the new address on it', done: false, createdAt: 0 }, { id: 'c', title: 'Call Sam', done: false, createdAt: 0 }],
  comments: [{ id: 'n1', text: 'Stand-up moved to eleven', createdAt: Date.UTC(2026, 10, 17, 3, 12), pinned: true }, { id: 'n2', text: 'Ask about the icons', createdAt: Date.UTC(2026, 10, 17, 9, 47) }],
})
const desktop = (item, more = {}) => ({ page: 'desktop-companion', viewport: [170, 190], still: true, settle: 1000, ...more, invoke: { 'companion:get': item, 'companion:resize': null, ...more.invoke } })
const OPEN = { viewport: [340, 500] }
const sheet = [{ click: 'Click to open tasks & comments' }]
/** The companion's card on Home; `width` when it is open. */
const card = (settings, more = {}, width = 236) => ({ still: true, flat: true, steps: open, settle: 1000, clip: [531 - (width - 236) / 2, 13, width, 136], ...more, settings })
const NIGHT = Date.UTC(2026, 10, 17, 18, 0, 30)
const poke = (n) => Array.from({ length: n }, () => ({ click: 'toasty companion' }))
const companions = {
  ...Object.fromEntries(PALS.flatMap((p) => [
    [`pal-${p}`, desktop(pal(p))],
    [`pal-${p}-working`, desktop(pal(p), { settle: 800, invoke: { 'agents:get': { connected: true, sessions: [ASKING] } } })],
    [`pal-${p}-asleep`, card({ avatar: p }, { now: NIGHT, store: { reminders: [] } })],
  ])),
  // Where the package takes its luck from: React's name for the part, `_r_0_` and `_r_f_`.
  'pal-mech': { ...desktop(pal('mech')), seed: 0.7 },
  'pal-mech-working': { ...desktop(pal('mech'), { settle: 800, invoke: { 'agents:get': { connected: true, sessions: [ASKING] } } }), seed: 0.7 },
  'pal-mech-asleep': card({ avatar: 'mech' }, { now: NIGHT, store: { reminders: [] }, seed: 0.734 }),
  // Asked in the middle of its wiggle, which it then has to finish.
  'pal-toasty-working': desktop(pal('toasty'), { settle: 800, steps: [{ wait: 600 }, { emit: ['agents:update', [ASKING]] }] }),
  'pal-love': desktop(pal('toasty'), { steps: poke(3), settle: 900 }),
  'pal-dizzy': desktop(pal('toasty'), { steps: poke(6), settle: 1000 }),
  'card-time-open': card({}, { steps: [...open, { click: 'Show the day' }] }, 330),
  'card-night-open': card({}, { now: NIGHT, store: { reminders: [] }, steps: [...open, { click: 'Show the day' }] }, 330),
  // The pointer is on the card: the companion looks at what the card shows, and offers to leave the notch.
  'card-look': card({}, { steps: [...open, { point: [580, 60] }] }),
  'card-focus-look': card({ companionMode: 'focus', focusMinutes: 0.1 }, { settle: 1100, steps: [...open, { click: 'Start focus' }, { point: [580, 60] }] }),
  'card-focus': card({ companionMode: 'focus' }),
  'card-focus-lengths': card({ companionMode: 'focus' }, { steps: [...open, { click: 'Pick a length' }] }),
  'card-focus-running': card({ companionMode: 'focus', focusMinutes: 0.1 }, { settle: 1100, steps: [...open, { click: 'Start focus' }] }),
  'card-focus-paused': card({ companionMode: 'focus', focusMinutes: 0.1 }, { steps: [...open, { click: 'Start focus' }, { wait: 2500 }, { click: 'Pause focus' }] }),
  'card-reminder': card({ companionMode: 'reminder' }),
  'card-reminder-none': card({ companionMode: 'reminder' }, { store: { reminders: [] } }),
  'card-reminder-open': card({ companionMode: 'reminder' }, { steps: [...open, { click: 'Show the reminders' }] }, 520),
  'card-reminder-open-none': card({ companionMode: 'reminder' }, { store: { reminders: [] }, steps: [...open, { click: 'Show the reminders' }] }, 520),
  'card-screen': card({ companionMode: 'screen' }),
  'card-ai-errors': { ...card({}), invoke: { 'ai:limits': [{ name: 'Claude', error: 'expired' }, { name: 'Codex', error: 'unavailable' }] }, clip: undefined },
  'desktop-note': desktop(HELD),
  'desktop-tasks': desktop(HELD, { ...OPEN, steps: sheet }),
  'desktop-tasks-none': desktop(pal('mochi'), { ...OPEN, steps: sheet }),
  'desktop-notes': desktop(HELD, { ...OPEN, steps: [...sheet, { click: 'Notes2' }] }),
  'desktop-notes-none': desktop(pal('mochi'), { ...OPEN, steps: [...sheet, { click: 'Notes' }] }),
  'desktop-pals': desktop(HELD, { ...OPEN, steps: [...sheet, { click: 'Pal' }] }),
}

// ---- the player, the tasks, the status and the apps by themselves on Home
const shelf = (settings, more = {}) => ({ still: true, steps: open, settle: 1000, clip: [560, 0, 800, 230], ...more, settings: { showAvatar: false, showMusic: false, showAiUsage: false, ambientVideo: false, ...settings } })
const song = (reply, steps = []) => shelf({ showMusic: true, showTasks: false }, { invoke: { 'lyrics:get': reply }, steps: [...open, { click: 'Show lyrics' }, { wait: 1200 }, ...steps] })
const row = (settings, more = {}) => shelf({ showMusic: true, showTasks: false, appsOn: ['glance'], ...settings }, { clip: [560, 0, 800, 460], ...more })
const LISTENING = { mic: true, camera: true, micApps: ['Google Chrome'], cameraApps: ['A meeting app with a long name'] }
const TODO = ['Review the launch checklist', 'Reply to Maya about the icon set and the colours of the new buttons', 'Book flights', 'Call Sam', 'Water the plants'].map((label, i) => ({ id: `t${i}`, label, done: false }))
const everyday = {
  'home-tasks': shelf({ showStatus: true }, { invoke: { 'privacy:get': { ...fixtures.invoke['privacy:get'], ...LISTENING } } }),
  'home-tasks-more': shelf({ showStatus: true }, { store: { todos: TODO }, steps: [...open, { click: 'Usage' }] }),
  'home-tasks-done': shelf({ showStatus: true }, { store: { todos: TODO.map((t) => ({ ...t, done: true })) }, invoke: { 'battery:get': { level: 1, charging: true, supported: false } } }),
  'home-tasks-none': shelf({}, { store: { todos: [] } }),
  'home-tasks-add': shelf({}, { steps: [...open, { click: 'Add a task' }] }),
  'home-edit-row': shelf({ homeWidgets: ['clock', 'progress'] }, { steps: [...open, { click: 'Edit Home' }], invoke: { 'ai:limits': [] } }),
  'home-time': shelf({ showTasks: false }, { invoke: { 'ai:limits': [] } }),
  'home-paused': shelf({ showMusic: true, showTasks: false }, { invoke: { 'smtc:get': { ...fixtures.invoke['smtc:get'], sourceAppId: 'chrome.exe', title: 'A much longer title than the card has any room for', artist: 'Somebody with a rather long name as well', isPlaying: false, thumbnailUrl: null } } }),
  'home-lyrics-next': song(fixtures.invoke['lyrics:get'], [{ wait: 7000 }]),
  'home-lyrics-plain': song({ synced: null, plain: ['Paper lanterns on the water', 'Counting every little light', '', 'Hold the line until the morning', 'We will make it home tonight', 'Soft and slow, the river carries', 'All the names we used to know'] }),
  'home-lyrics-none': song(null),
  'apps-side': row({ deskApps: 'most' }),
  'apps-favorites': row({ deskApps: 'favorites', favoriteApps: fixtures.invoke['apps:top'].slice(0, 3).map((a) => a.id), dockSide: 'left' }),
  'apps-name': row({ deskApps: 'favorites', favoriteApps: fixtures.invoke['apps:top'].slice(0, 2).map((a) => a.id), dockSide: 'left' }, { steps: [...open, { point: [917, 187] }, { wait: 600 }] }),
  'apps-none': row({ deskApps: 'favorites', dockSide: 'left' }),
  'apps-picker': row({ deskApps: 'favorites', favoriteApps: fixtures.invoke['apps:top'].slice(0, 2).map((a) => a.id), dockSide: 'left' }, { steps: [...open, { click: 'Add a favourite app' }] }),
}

export const scenarios = {
  ...everyday,
  ...companions,
  'each-native': each('native'),
  'each-S': each('S'),
  'each-B': each('B'),
  'each-M': each('M'),
  'each-L': each('L'),
  ...planning(),
  ...everydays(),
  ...developer(),
  ...telemetry(),
  'closed-idle': { invoke: quiet },
  'closed-playing': {},
  'closed-ai': { invoke: quiet, settings: { collapsedRight: 'ai' } },
  'closed-screen': { invoke: quiet, settings: { collapsedRight: 'screen' } },
  'closed-notification': { invoke: quiet, steps: [{ wait: 12500 }, { emit: ['activity:event', { kind: 'notification', app: 'Slack', title: 'Maya', body: 'The icons are ready for a look' }] }], settle: 900 },
  'closed-agent': { invoke: { ...quiet, 'agents:get': { connected: true, sessions: [AGENT] } }, settings: { showAgents: true } },
  'closed-tucked': { invoke: { ...quiet, 'notch:tucked': true } },
  'home': { steps: open },
  'home-quiet': { invoke: quiet, steps: open },
  'home-widgets': { steps: open, settings: { showAiUsage: false, showTasks: false, homeWidgets: ['stopwatch', 'nowplaying', 'weather'], weatherPlace: { name: 'Pune', lat: 18.52, lon: 73.86 } } },
  'home-lyrics': { steps: [...open, { click: 'Show lyrics' }] },
  'home-edit': { steps: [...open, { click: 'Edit Home' }] },
  'home-focus': { steps: open, settings: { companionMode: 'focus' } },
  'home-reminder': { steps: open, settings: { companionMode: 'reminder' } },
  'desk': { steps: tab('Focus & tasks') },
  'files-empty': { steps: tab('Files'), invoke: { 'files:describe': [] } },
  'files': { steps: tab('Files'), store: { shelf: ['a', 'b', 'c'] } },
  'widgets': { steps: tab('Widgets') },
  'widgets-sizes': { steps: [...tab('Widgets'), { wait: 900 }, rightClick(650, 60)] },
  'widgets-few': { steps: tab('Widgets'), settings: { widgetOrder: ['clock', 'news', 'water'], widgetSizes: { calendar: 'S', clock: 'M' } } },
  'home-stack': { steps: [...open, { click: 'Storage' }], settings: { showAiUsage: false, showTasks: false, showStack: true } },
  'agent-ask': { invoke: { 'agents:get': { connected: true, sessions: [ASKING] } }, settings: { showAgents: true } },
  'clipboard': { steps: [...open, { click: 'Clipboard history' }] },
  'clipboard-empty': { invoke: { 'clipboard:list': [] }, steps: [...open, { click: 'Clipboard history' }] },
  'clipboard-full': { invoke: { 'clipboard:list': Array.from({ length: 14 }, (_, i) => ({ id: `c${i}`, text: `Line ${i + 1} of a list that is long enough to need more than one row in here, and then some`, pinned: i < 2, at: at(i) })) }, steps: [...open, { click: 'Clipboard history' }] },
  'agent-chat': chat([AGENT], CHAT),
  'agent-chat-prose': chat([QUESTION, OTHER], [{ id: 'm9', role: 'assistant', text: PROSE, timestamp: at(1) }], { 'agents:get-diffs': [] }),
  'agent-chat-question': chat([ASKING], [CHAT[0], { id: 'm8', role: 'tool', text: `AskUserQuestion: ${JSON.stringify({ questions: CHOICES })}`, timestamp: at(1) }]),
  'agent-chat-empty': chat([OTHER], [], { 'agents:get-diffs': [] }),
  'agent-diff': { ...chat([AGENT], CHAT), steps: [...tab('Agent chat'), { wait: 300 }, { tap: 'Changes', js: () => [...document.querySelectorAll('button')].find((b) => b.textContent.startsWith('Changes')).click() }] },
  'agent-diff-none': { ...chat([AGENT], CHAT, { 'agents:get-diffs': [] }), steps: [...tab('Agent chat'), { wait: 300 }, { click: 'Changes' }] },
  'agent-question': { invoke: agents(QUESTION, { ...ASKING, id: 's2' }), settings: { showAgents: true } },
  'capture': caught,
  'capture-rename': { ...caught, steps: [...caught.steps, { wait: 900 }, { click: 'Rename' }], settle: 900 },
  'timer-done': { invoke: quiet, settings: { companionMode: 'focus' }, settle: 1500, steps: [
    { js: () => { Math.random = () => 0.3 } }, { emit: ['notch:toggle'] }, { wait: 900 }, { click: 'Start' }, { wait: 300 }, { emit: ['notch:toggle'] }, { wait: 900 },
    { later: 26 * 60_000, js: () => { const now = Date.now(); Date.now = () => now + 26 * 60_000 } },
  ] },
  'reminder-ringing': { invoke: quiet, store: { reminders: [{ id: 'r9', at: at(1), message: 'Send the invoice to the printer before they close for lunch' }] } },
  'dictation': listen(''),
  'dictation-heard': listen('Send the build to Maya'),
  'home-latte': { steps: open, settings: { theme: 'catppuccin-latte' } },
  'home-left-dock': { steps: open, settings: { dockSide: 'left' } },
  'settings': { page: 'settings', viewport: [980, 680] },
  'settings-home': page('Home', { viewport: [980, 1500], settings: { homeWidgets: ['clock'], cardOrder: ['tasks', 'clock'] } }),
  'settings-account': page('About'),
  'settings-widgets': page('Widgets', { viewport: [980, 3400], steps: [{ click: 'CountdownSet a date' }] }),
  'settings-widgets-set': page('Widgets', { viewport: [980, 4800], settings: { homeWidgets: ['clock'], weatherPlace: { name: 'Pune, Maharashtra, India', lat: 18.52, lon: 73.86 }, icsUrl: 'https://example.com/basic.ics', newsFeed: 'https://feeds.bbci.co.uk/news/world/rss.xml', cryptoCoins: ['bitcoin'], countdownLabel: 'Launch', countdownDate: '2026-12-24', waterGoal: 1 }, invoke: { 'github:has-token': true, 'github:get-repo-path': 'C:\\Sample\\sample-app' }, steps: ['WeatherPune', 'EventsConnected', 'GitHub@sample', 'NewsBBC World', 'Crypto1 coin · USD', 'World clock4 cities', 'CountdownLaunch', 'Water1 glasses a day'].map((click) => ({ click })) }),
  // By way of About: on Home, "Companion" is a switch.
  'settings-companion': { page: 'settings', viewport: [980, 900], steps: ['About', 'Companion'].flatMap((click) => [{ click }, { wait: 500 }]) },
  'settings-phone': phone(PHONE),
  'settings-phone-pairing': phone(PHONE, { click: 'Pairing & QR' }),
  'settings-phone-public': phone(PUBLIC, { click: 'Pairing & QR' }),
  'settings-phone-history': phone(PHONE, { click: 'Transfers (5)' }),
  'settings-look': page('Look', { viewport: [980, 1500], steps: [{ click: 'Tabs' }, { click: 'Apps bar' }] }),
  'settings-usage': page('Screen time', { viewport: [980, 1200] }),
  'settings-usage-day': page('Screen time', { viewport: [980, 1200], invoke: { 'screentime:report': { ...fixtures.invoke['screentime:report'], tracking: false, weekTop: { name: 'Visual Studio Code', ms: 540 * 60_000 } } }, steps: [{ click: 'Fri' }] }),
  'settings-general': page('General', { viewport: [980, 1400], invoke: { 'display:get-all': SCREENS.slice(0, 2), 'update:get': { status: 'downloading', version: '1.2.0', next: '1.3.0', percent: 42 } }, steps: [{ click: 'More options' }] }),
  'settings-displays': page('General', { viewport: [980, 1300], settings: { notchStyle: 'glass' }, invoke: { 'display:get-all': SCREENS, 'app:is-store': true, 'update:get': { status: 'store', version: '1.2.0' }, 'shortcut:state': { ...fixtures.invoke['shortcut:state'], active: false, controlCenterActive: false, hideNotchActive: false } }, steps: [{ click: 'More options' }] }),
  'settings-latte': page('Look', { settings: { theme: 'catppuccin-latte' } }),
  'settings-search': { page: 'settings', viewport: [980, 680], steps: [{ type: ['Search settings', 'clock'] }] },
}
