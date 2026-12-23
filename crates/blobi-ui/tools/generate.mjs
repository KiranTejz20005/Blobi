// Turns the web app's compiled stylesheet and the Lucide icons it imports into static Rust tables:
//   node tools/generate.mjs      (needs node_modules, and app/ from `npx nextron build --no-pack`)
// The native UI then uses the same class strings as the React source, with the same meaning and order.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(fileURLToPath(new URL('.', import.meta.url)), '../../../archive')
const out = resolve(fileURLToPath(new URL('.', import.meta.url)), '../src')
const files = (dir, test) => readdirSync(dir, { withFileTypes: true, recursive: true }).filter((f) => f.isFile() && test.test(f.name)).map((f) => join(f.parentPath, f.name))

// ---- stylesheet ---------------------------------------------------------------------------
const css = files(join(root, 'app/_next/static'), /\.css$/).map((f) => readFileSync(f, 'utf8')).join('').replace(/\/\*.*?\*\//gs, '')

/** Splits a block's body into declarations and nested rules, in order. */
const parse = (text) => {
  const items = []
  let i = 0, from = 0, paren = 0, quote = ''
  while (i < text.length) {
    const c = text[i]
    if (quote) { if (c === '\\') i++; else if (c === quote) quote = '' }
    else if (c === '\\') i++
    else if (c === '"' || c === "'") quote = c
    else if (c === '(') paren++
    else if (c === ')') paren--
    else if (!paren && (c === ';' || c === '{')) {
      const head = text.slice(from, i).trim()
      if (c === ';') { if (head) items.push({ decl: head }) }
      else {
        let depth = 1, j = i + 1
        for (; depth; j++) { if (text[j] === '\\') j++; else if (text[j] === '{') depth++; else if (text[j] === '}') depth-- }
        items.push({ head, body: parse(text.slice(i + 1, j - 1)) })
        i = j - 1
      }
      from = i + 1
    }
    i++
  }
  const rest = text.slice(from).trim()
  if (rest) items.push({ decl: rest })
  return items
}

/** Variables a theme or an element may change; everything else in the theme is a constant. */
const LIVE = /^--(notch-bg|notch-ear|card-|text-primary|text-secondary|dock-|accent|tw-|color-ios-)/
const constants = {}
const live = {}
const initial = {}
const split = (decl) => { const i = decl.indexOf(':'); return [decl.slice(0, i).trim(), decl.slice(i + 1).trim()] }

const number = (n) => String(+(+n).toFixed(5)).replace(/^(-?)0\./, '$1.')
const resolveValue = (value) => {
  let before
  do {
    before = value
    value = value.replace(/var\((--[\w-]+)\)/g, (all, name) => (LIVE.test(name) ? all : constants[name] ?? all))
    value = value.replace(/var\((--[\w-]+),\s*([^()]*(?:\([^()]*\)[^()]*)*)\)/g, (all, name, fallback) => (LIVE.test(name) ? all : constants[name] ?? fallback))
  } while (value !== before)
  value = value.replace(/(-?[\d.]+)rem\b/g, (_, n) => `${number(n * 16)}px`)
  do {
    before = value
    value = value.replace(/calc\((-?[\d.]+)(px|%|)\s*\*\s*(-?[\d.]+)\)/g, (_, a, unit, b) => `${number(a * b)}${unit}`)
    value = value.replace(/calc\((-?[\d.]+)\s*\/\s*(-?[\d.]+)\s*\*\s*100%\)/g, (_, a, b) => `${number((a / b) * 100)}%`)
    value = value.replace(/calc\((-?[\d.]+)\s*\/\s*(-?[\d.]+)\)/g, (_, a, b) => number(a / b))
  } while (value !== before)
  return value
}

/** Splits a selector list at its commas, not at escaped ones or those inside brackets. */
const commas = (head) => {
  const parts = ['']
  let depth = 0
  for (let i = 0; i < head.length; i++) {
    const c = head[i]
    if (c === '\\') { parts[parts.length - 1] += c + head[++i]; continue }
    if (c === '(' || c === '[') depth++
    if (c === ')' || c === ']') depth--
    if (c === ',' && !depth) parts.push('')
    else parts[parts.length - 1] += c
  }
  return parts
}

const rules = []
const keyframes = {}
const visit = (items, selectors, conds) => {
  const own = items.filter((x) => x.decl).map((x) => split(x.decl))
  if (selectors && own.length) rules.push({ selectors, conds, decls: own })
  for (const { head, body } of items.filter((x) => x.head !== undefined)) {
    if (head.startsWith('@layer theme') || head === ':root,:host' || head === ':root') {
      const take = (list) => list.forEach((x) => (x.decl ? (([k, v]) => { (LIVE.test(k) ? live : constants)[k] = v })(split(x.decl)) : take(x.body)))
      take(body)
    } else if (head.startsWith('@layer')) visit(body, selectors, conds)
    else if (head.startsWith('@property')) {
      const d = Object.fromEntries(body.map((x) => split(x.decl)))
      if (d['initial-value'] !== undefined) initial[head.slice(10).trim()] = d['initial-value']
    } else if (head.startsWith('@keyframes')) keyframes[head.slice(11).trim()] = body
    else if (head.startsWith('@supports')) { if (/color-mix/.test(head)) visit(body, selectors, conds) }
    else if (head.startsWith('@media')) {
      const query = head.slice(6).trim(), extra = []
      let known = true
      for (const part of query.split(/\s+and\s+/)) {
        const width = part.match(/^\((min|max)-width:\s*([\d.]+)(rem|px)\)$/)
        if (width) extra.push(`${width[1]}w${width[2] * (width[3] === 'rem' ? 16 : 1)}`)
        else if (/hover:\s*hover|pointer:\s*fine/.test(part)) continue
        else if (/prefers-reduced-motion:\s*reduce/.test(part)) extra.push('calm')
        else if (/prefers-contrast:\s*more/.test(part)) extra.push('contrast')
        else if (/prefers-reduced-transparency/.test(part)) extra.push('opaque')
        else known = false
      }
      if (known) visit(body, selectors, [...conds, ...extra])
    } else if (head.startsWith('@')) continue
    else visit(body, selectors ? selectors.map((s) => (head.includes('&') ? head.replaceAll('&', s) : `${s} ${head}`)) : commas(head), conds)
  }
}
visit(parse(css), null, [])

const unescape = (s) => s.replace(/\\([0-9a-f]{1,6}) ?|\\(.)/gi, (_, hex, c) => (hex ? String.fromCodePoint(parseInt(hex, 16)) : c))
const NAME = /^\.((?:\\.|[\w-])+)/
const pseudo = { ':hover': 'hover', ':active': 'active', ':focus': 'focus', ':focus-visible': 'focus-visible', ':focus-within': 'focus-within', ':disabled': 'disabled', ':enabled': 'enabled', ':last-child': 'last', ':first-child': 'first', '::placeholder': 'placeholder', ':first-letter': 'first-letter', '>*': 'child', '>:not(:last-child)': 'between' }
const entries = []
const skipped = new Set()
rules.forEach(({ selectors, conds, decls }, order) => {
  for (let selector of selectors) {
    selector = selector.trim().replace(/^:where\((.*)\)$/, '$1')
    const name = selector.match(NAME)
    if (!name) { skipped.add(selector); continue }
    let rest = selector.slice(name[0].length)
    const cond = [...conds]
    while (rest) {
      const group = rest.match(/^:is\(:where\((\.group(?:\\\/[\w-]+)?)\)((?::[\w-]+)|\[aria-pressed=true\]) \*\)/)
      if (group) { cond.push(`group${unescape(group[1]).slice(6)}:${group[2].startsWith('[') ? 'pressed' : group[2].slice(1)}`); rest = rest.slice(group[0].length); continue }
      const key = Object.keys(pseudo).filter((p) => rest.startsWith(p)).sort((a, b) => b.length - a.length)[0]
      if (!key) break
      cond.push(pseudo[key]); rest = rest.slice(key.length)
    }
    if (rest) { skipped.add(selector); continue }
    const merged = new Map()
    for (const [k, v] of decls) {
      if (/^(-webkit-(?!line-clamp|mask-image)|-moz)/.test(k)) continue
      const important = v.endsWith('!important')
      merged.delete(k)
      merged.set(k, resolveValue(v.replace(/\s*!important$/, '')) + (important ? '!' : ''))
    }
    if (merged.size) entries.push({ name: unescape(name[1]), order, cond: cond.join(' '), decls: [...merged].map(([k, v]) => `${k}:${v}`).join(';') })
  }
})

// Keep only what the source mentions, plus what globals.css adds by hand.
const source = files(join(root, 'renderer'), /\.(tsx?|css)$/).map((f) => readFileSync(f, 'utf8')).join('\n')
const used = entries.filter((e) => source.includes(e.name))
used.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : a.order - b.order))
const str = (s) => (/["\\]/.test(s) ? `r#"${s}"#` : `"${s}"`)
let rs = `// Generated by tools/generate.mjs from the web app's stylesheet. Do not edit.\n\n/// (class, place in the stylesheet, condition, declarations), sorted by class.\n#[rustfmt::skip]\npub static CLASSES: &[(&str, u16, &str, &str)] = &[\n`
for (const e of used) rs += `    (${str(e.name)}, ${e.order}, ${str(e.cond)}, ${str(e.decls)}),\n`
rs += `];\n\n/// What the \`--tw-*\` variables start as on every element.\n#[rustfmt::skip]\npub static INITIAL: &[(&str, &str)] = &[\n`
for (const k of Object.keys(initial).sort()) rs += `    (${str(k)}, ${str(resolveValue(initial[k]))}),\n`
rs += `];\n\n/// The theme's own variables, before a colour theme changes them.\n#[rustfmt::skip]\npub static ROOT: &[(&str, &str)] = &[\n`
for (const k of Object.keys(live).sort()) rs += `    (${str(k)}, ${str(resolveValue(live[k]))}),\n`
rs += '];\n'
writeFileSync(join(out, 'css/table.rs'), rs)
console.log(`${used.length} class rules (${entries.length - used.length} unused dropped), ${Object.keys(initial).length} initial values; skipped selectors: ${skipped.size}`)
console.log('keyframes:', Object.keys(keyframes).join(', '))
console.log([...skipped].filter((s) => s.startsWith('.')).join('\n'))

// ---- icons --------------------------------------------------------------------------------
const lucide = join(root, 'node_modules/lucide-react/dist/esm')
const barrel = readFileSync(join(lucide, 'lucide-react.mjs'), 'utf8')
const where = {}
for (const m of barrel.matchAll(/export \{([^}]*)\} from '([^']+)'/g)) for (const n of m[1].split(',')) { const alias = n.trim().match(/^default as (\w+)$/); if (alias) where[alias[1]] = m[2] }
const names = new Set()
for (const f of files(join(root, 'renderer'), /\.tsx?$/)) for (const m of readFileSync(f, 'utf8').matchAll(/import \{([^}]*)\} from 'lucide-react'/gs)) for (const n of m[1].split(',')) { const x = n.trim().split(/\s+as\s+/)[0]; if (x && !x.startsWith('type ') && x !== 'LucideIcon') names.add(x) }
const missing = []
let icons = `// Generated by tools/generate.mjs from lucide-react (ISC licence). Do not edit.\n\n/// (React name, the shapes inside its 24 x 24 view box), sorted by name.\n#[rustfmt::skip]\npub static LUCIDE: &[(&str, &str)] = &[\n`
for (const name of [...names].sort()) {
  const file = where[name]
  if (!file) { missing.push(name); continue }
  const code = readFileSync(join(lucide, file), 'utf8')
  const data = code.match(/const __iconData = (\{[\s\S]*?\n\});/)
  if (!data) { missing.push(name); continue }
  const shapes = new Function(`return ${data[1]}`)().node
  icons += `    ("${name}", r#"${shapes.map(([tag, { key, ...a }]) => `<${tag} ${Object.entries(a).map(([k, v]) => `${k}="${v}"`).join(' ')}/>`).join('')}"#),\n`
}
icons += `];

/// The shapes of a Lucide icon.
pub fn lucide(name: &str) -> Option<&'static str> {
    LUCIDE.binary_search_by(|(n, _)| (*n).cmp(name)).ok().map(|i| LUCIDE[i].1)
}
`
writeFileSync(join(out, 'icons.rs'), icons)
console.log(`${names.size - missing.length} icons; missing: ${missing.join(', ') || 'none'}`)
