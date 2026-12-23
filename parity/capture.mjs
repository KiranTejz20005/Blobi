// Photographs the original React UI (the exported `app/`) in headless Chrome, with sample data and a stopped clock.
//   node capture.mjs [--out dir] [--scale 1] [--css rules] [name ...]
// --css adds a stylesheet, to find out what makes a picture differ; never use it for ref/.
// Each scenario gives <name>.png (transparent) and <name>.json (every visible box and line of text, measured).
import { spawn } from 'node:child_process'
import { createServer } from 'node:http'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { extname, join, normalize, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { fixtures } from './fixtures.mjs'
import { extraSizes, scenarios } from './scenarios.mjs'

const here = fileURLToPath(new URL('.', import.meta.url))
const app = resolve(here, '../archive/app')
const args = process.argv.slice(2)
const flag = (name, fallback) => { const i = args.indexOf(`--${name}`); return i < 0 ? fallback : args.splice(i, 2)[1] }
const out = resolve(flag('out', join(here, 'ref')))
const scale = Number(flag('scale', '1'))
const extra = flag('css', '')
const names = args.length ? args : Object.keys(scenarios)
// The Widgets tab's own order, read from the source so the two cannot drift.
const WIDGETS = [...readFileSync(resolve(here, '../archive/renderer/lib/widgets.ts'), 'utf8').matchAll(/\{ id: '(\w+)', label: .*? w: \d/g)].map((m) => m[1])
const chrome = process.env.CHROME ?? 'C:/Program Files/Google/Chrome/Application/chrome.exe'
if (!existsSync(join(app, 'home/index.html'))) throw new Error('app/ is missing: run `npx nextron build --no-pack` first')

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.woff2': 'font/woff2', '.mp4': 'video/mp4', '.json': 'application/json', '.svg': 'image/svg+xml' }
const server = createServer((req, res) => {
  let file = normalize(join(app, decodeURIComponent(new URL(req.url, 'http://x').pathname)))
  if (!file.startsWith(app)) return res.writeHead(403).end()
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html')
  if (!existsSync(file)) return res.writeHead(404).end()
  res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file))
})
await new Promise((done) => server.listen(0, '127.0.0.1', done))
const origin = `http://127.0.0.1:${server.address().port}`

/** Runs before the page's own scripts: a stopped clock, repeatable randomness and a stand-in for the preload bridge. */
const setup = (data) => {
  const RealDate = Date
  globalThis.Date = class extends RealDate {
    constructor(...a) { a.length ? super(...a) : super(globalThis.Date.now()) }
    static now() { return data.now + (data.still ? Math.floor(performance.now()) : 0) }
  }
  if (data.still) {
    // The page's whole idea of time, moved on by hand: 60 frames to the second, and nothing in between.
    const next = requestAnimationFrame.bind(globalThis)
    const frames = new Map(), timers = new Map()
    let now = 0, id = 0
    performance.now = () => now
    globalThis.requestAnimationFrame = (f) => (frames.set(++id, f), id)
    globalThis.cancelAnimationFrame = (i) => void frames.delete(i)
    const timer = (every) => (f, ms = 0, ...a) => (timers.set(++id, { at: now + Math.max(ms, 1), every: every && Math.max(ms, 1), run: () => f(...a) }), id)
    globalThis.setTimeout = timer(false)
    globalThis.setInterval = timer(true)
    globalThis.clearTimeout = globalThis.clearInterval = (i) => void timers.delete(i)
    // Motion would hand fades to the browser, whose clock is another.
    delete Element.prototype.animate
    globalThis.__pass = async (ms) => {
      for (let n = Math.ceil((ms * 60) / 1000); n > 0; n--) {
        await new Promise(next)
        now += 1000 / 60
        for (const [i, t] of [...timers].filter(([, t]) => t.at <= now).sort((a, b) => a[1].at - b[1].at)) {
          if (!timers.has(i)) continue
          if (t.every) t.at += t.every
          else timers.delete(i)
          t.run()
        }
        const due = [...frames]
        frames.clear()
        for (const [, f] of due) f(now)
      }
    }
  }
  let seed = 7
  Math.random = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646
  const listeners = {}
  const missing = new Set()
  window.__parity = { emit: (channel, ...a) => (listeners[channel] ?? []).slice().forEach((f) => f(...a)), missing, sent: [] }
  const copy = (v) => (v === undefined ? undefined : JSON.parse(JSON.stringify(v)))
  window.bridge = {
    send: (channel, value) => window.__parity.sent.push([channel, value]),
    pathOf: () => '',
    invoke: async (channel, ...a) => {
      if (channel === 'store:get') return copy(data.store[a[0]])
      if (channel === 'store:set') { data.store[a[0]] = copy(a[1]); return true }
      if (channel in data.invoke) return copy(data.invoke[channel])
      missing.add(channel)
      return null
    },
    on: (channel, f) => { (listeners[channel] ??= []).push(f); return () => { listeners[channel] = listeners[channel].filter((x) => x !== f) } },
  }
}

/** Every visible box that paints something, and every line of text, in paint order. */
const measure = (cell) => {
  const items = []
  const root = cell === undefined ? document.body : window.__parity.cells[cell]
  const from = cell === undefined ? { left: 0, top: 0 } : root.getBoundingClientRect()
  const n = (v) => Math.round(v * 100) / 100
  const box = (r) => [n(r.left - from.left), n(r.top - from.top), n(r.width), n(r.height)]
  const none = (v) => ['none', 'normal', 'auto', '0px', 'rgba(0, 0, 0, 0)', ''].includes(v)
  const walk = (el, depth, fade) => {
    const s = getComputedStyle(el)
    if (s.display === 'none' || s.visibility === 'hidden') return
    const opacity = fade * Number(s.opacity)
    if (opacity < 0.01) return
    const r = el.getBoundingClientRect()
    if (el.tagName.toLowerCase() === 'svg') {
      items.push({ svg: el.outerHTML, box: box(r), color: s.color, opacity: n(opacity), depth })
      return
    }
    const paint = {}
    for (const [key, value] of Object.entries({ background: s.backgroundColor, image: s.backgroundImage, shadow: s.boxShadow, filter: s.filter, backdrop: s.backdropFilter, transform: s.transform, clip: s.clipPath, mask: s.maskImage })) if (!none(value)) paint[key] = value
    if (s.borderTopWidth !== '0px' || s.borderBottomWidth !== '0px') paint.border = `${s.borderTopWidth} ${s.borderRightWidth} ${s.borderBottomWidth} ${s.borderLeftWidth} ${s.borderTopStyle} ${s.borderTopColor}`
    if (Object.keys(paint).length || ['IMG', 'CANVAS', 'VIDEO', 'INPUT', 'TEXTAREA'].includes(el.tagName)) {
      if (s.borderRadius !== '0px') paint.radius = s.borderRadius
      if (s.overflow !== 'visible') paint.overflow = s.overflow
      const label = el.getAttribute('aria-label')
      items.push({ tag: el.tagName.toLowerCase(), ...(label && { label }), box: box(r), ...paint, opacity: n(opacity), depth })
    }
    for (const child of el.childNodes) {
      if (child.nodeType === 1) walk(child, depth + 1, opacity)
      else if (child.nodeType === 3 && child.data.trim()) {
        const range = document.createRange()
        range.selectNodeContents(child)
        items.push({
          text: child.data, lines: [...range.getClientRects()].map(box), color: s.color, font: s.fontFamily.split(',')[0].replaceAll('"', ''), size: parseFloat(s.fontSize), weight: Number(s.fontWeight),
          leading: s.lineHeight, tracking: s.letterSpacing, align: s.textAlign, overflow: s.textOverflow, transform: s.textTransform, opacity: n(opacity), depth,
        })
      }
    }
  }
  walk(root, 0, 1)
  return items
}

const profile = mkdtempSync(join(tmpdir(), 'blobi-parity-'))
const browser = spawn(chrome, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--force-color-profile=srgb', '--disable-lcd-text', '--mute-audio', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] })
let failed = 0
try {
  const endpoint = await new Promise((done, fail) => {
    let log = ''
    browser.stderr.on('data', (d) => { log += d; const m = log.match(/DevTools listening on (ws:\S+)/); if (m) done(m[1]) })
    browser.on('exit', () => fail(new Error(`Chrome exited early: ${log}`)))
    setTimeout(() => fail(new Error(`Chrome did not start: ${log}`)), 20_000)
  })
  const ws = new WebSocket(endpoint)
  await new Promise((done, fail) => { ws.onopen = done; ws.onerror = fail })
  let id = 0
  const waiting = new Map()
  const errors = []
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data)
    if (m.id) { const w = waiting.get(m.id); waiting.delete(m.id); m.error ? w.fail(new Error(`${w.method}: ${m.error.message}`)) : w.done(m.result) }
    else if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map((x) => x.description ?? x.value).join(' '))
    else if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text)
  }
  const send = (method, params = {}, sessionId) => new Promise((done, fail) => { waiting.set(++id, { done, fail, method }); ws.send(JSON.stringify({ id, method, params, sessionId })) })
  const sleep = (ms) => new Promise((done) => setTimeout(done, ms))
  mkdirSync(out, { recursive: true })

  for (const name of names) {
    const s = scenarios[name]
    if (!s) throw new Error(`no scenario called ${name}`)
    const [width, height] = s.viewport ?? [1920, 640]
    const data = structuredClone(fixtures)
    data.still = s.still
    data.now = s.now ?? data.now
    Object.assign(data.store, s.store)
    Object.assign(data.store.settings, s.settings)
    Object.assign(data.invoke, s.invoke)
    errors.length = 0
    const { targetId } = await send('Target.createTarget', { url: 'about:blank' })
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true })
    const page = (method, params) => send(method, params, sessionId)
    const run = async (f, ...a) => {
      const { result, exceptionDetails } = await page('Runtime.evaluate', { expression: `(${f})(${a.map((x) => JSON.stringify(x)).join(',')})`, awaitPromise: true, returnByValue: true })
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
      return result.value
    }
    // Lets time go by: the browser's, or the page's own when it stands still.
    const pass = (ms) => (s.still ? run((ms) => globalThis.__pass(ms), ms) : sleep(ms))
    const mouse = (x, y) => page('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y })
    try {
      await page('Page.enable')
      await page('Runtime.enable')
      await page('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: s.scale ?? scale, mobile: false })
      await page('Emulation.setTimezoneOverride', { timezoneId: data.timezone })
      await page('Emulation.setLocaleOverride', { locale: 'en-US' })
      await page('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } })
      await page('Page.addScriptToEvaluateOnNewDocument', { source: `(${setup})(${JSON.stringify(data)})` })
      await page('Page.navigate', { url: `${origin}/${s.page ?? 'home'}/` })
      await sleep(900)
      await run(() => document.fonts.ready.then(() => true))
      const css = extra + (s.flat ? '*{will-change:auto!important}' : '')
      if (css) await run((css) => void document.head.insertAdjacentHTML('beforeend', `<style>${css}</style>`), css)
      if (s.still) await pass(900)
      for (const step of s.steps ?? []) {
        if (step.hover) { await mouse(960, 20); await mouse(960, 3); await pass(900) }
        if (step.point) await mouse(...step.point)
        if (step.wait) await pass(step.wait)
        if (step.emit) await run((a) => window.__parity.emit(...a), step.emit)
        if (step.js) await run(step.js)
        if (step.type) {
          await run((label) => document.querySelector(`[aria-label="${label}"]`).focus(), step.type[0])
          await page('Input.insertText', { text: step.type[1] })
        }
        if (step.click) {
          const hit = await run((want) => {
            const el = document.querySelector(`[aria-label="${CSS.escape(want).replaceAll('\\ ', ' ').replaceAll('\\&', '&')}"]`) ?? [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === want) ?? [...document.querySelectorAll('[title]')].find((b) => b.title === want)
            el?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
            return Boolean(el)
          }, step.click)
          if (!hit) throw new Error(`nothing to click called "${step.click}"; on offer: ${await run(() => [...document.querySelectorAll('[aria-label]')].map((e) => e.getAttribute('aria-label')).join(' | '))}`)
        }
      }
      await pass(s.settle ?? 1500)
      // Style transitions keep the browser's time.
      if (s.still) await sleep(800)
      if (s.each) {
        const cells = await run(() => {
          const grid = [...document.querySelectorAll('main div, div')].find((d) => getComputedStyle(d).gridAutoFlow.includes('dense') && d.children.length > 20)
          window.__parity.cells = grid ? [...grid.children] : []
          return window.__parity.cells.length
        })
        if (cells !== WIDGETS.length) throw new Error(`found ${cells} widgets, expected ${WIDGETS.length}`)
        let shots = 0
        for (let i = 0; i < cells; i++) {
          const id = WIDGETS[i]
          if (s.each !== 'native' && !extraSizes[id]?.includes(s.each)) continue
          const r = await run(async (i) => {
            const cell = window.__parity.cells[i], grid = cell.parentElement
            grid.style.maskImage = 'none'
            grid.scrollTop += cell.getBoundingClientRect().top - grid.getBoundingClientRect().top
            await new Promise((done) => setTimeout(done, 250))
            const b = cell.getBoundingClientRect(), g = grid.getBoundingClientRect()
            return { x: b.left, y: b.top, width: b.width, height: b.height, seen: b.top >= g.top - 1 && b.bottom <= g.bottom + 1 }
          }, i)
          if (!r.seen) throw new Error(`${id} did not fit in view`)
          const file = join(out, `widget-${id}-${s.each}`)
          const shot = await page('Page.captureScreenshot', { format: 'png', clip: { x: r.x, y: r.y, width: r.width, height: r.height, scale: 1 } })
          writeFileSync(`${file}.png`, Buffer.from(shot.data, 'base64'))
          writeFileSync(`${file}.json`, JSON.stringify({ name: `widget-${id}-${s.each}`, width: r.width, height: r.height, scale, items: await run(measure, i) }, null, 1) + '\n')
          shots++
        }
        const missing = await run(() => [...window.__parity.missing])
        console.log(`ok   ${name}: ${shots} widgets${missing.length ? `; no fixture for ${missing.join(', ')}` : ''}${errors.length ? `; page errors: ${errors.join(' / ').slice(0, 300)}` : ''}`)
        await send('Target.closeTarget', { targetId })
        continue
      }
      let items = await run(measure)
      if (items.some((i) => i.text?.startsWith('Application error'))) throw new Error('the page crashed')
      const missing = await run(() => [...window.__parity.missing])
      const [left, top, w, h] = s.clip ?? [0, 0, width, height]
      if (s.clip) {
        const moved = ([x, y, ...size]) => [x - left, y - top, ...size]
        const within = ([x, y, bw, bh]) => x + bw > 0 && x < w && y + bh > 0 && y < h
        items = items.map((i) => (i.lines ? { ...i, lines: i.lines.map(moved).filter(within) } : { ...i, box: moved(i.box) })).filter((i) => (i.lines ? i.lines.length : within(i.box)))
      }
      const shot = await page('Page.captureScreenshot', { format: 'png', ...(s.clip && { clip: { x: left, y: top, width: w, height: h, scale: 1 } }) })
      writeFileSync(join(out, `${name}.png`), Buffer.from(shot.data, 'base64'))
      writeFileSync(join(out, `${name}.json`), JSON.stringify({ name, width: w, height: h, scale: s.scale ?? scale, items }, null, 1) + '\n')
      console.log(`ok   ${name}: ${items.length} items${missing.length ? `; no fixture for ${missing.join(', ')}` : ''}${errors.length ? `; page errors: ${errors.join(' / ').slice(0, 300)}` : ''}`)
    } catch (e) {
      failed++
      console.log(`FAIL ${name}: ${e.message}${errors.length ? `; page errors: ${errors.join(' / ').slice(0, 300)}` : ''}`)
    }
    await send('Target.closeTarget', { targetId })
  }
  await send('Browser.close').catch(() => {})
} finally {
  browser.kill()
  server.close()
  await new Promise((done) => setTimeout(done, 500))
  try { rmSync(profile, { recursive: true, force: true }) } catch {}
}
process.exit(failed ? 1 : 0)
