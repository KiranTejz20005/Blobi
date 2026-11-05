/**
 * A small RSS 2.0 / Atom reader for the News widget: headline, link, source and
 * time for each item. Pure, so it is tested on its own. It is deliberately not a
 * full XML parser: feeds are read with patterns, text is decoded and stripped of
 * markup, and only http(s) links are kept.
 */

export interface NewsItem {
  title: string
  link: string
  /** Ms since the epoch; 0 when the feed gave none. */
  at: number
  /** The site the headline is from: the item's own source, else the feed's title. */
  source: string
}

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ', rsquo: '’', lsquo: '‘', rdquo: '”', ldquo: '“', ndash: '–', mdash: '—', hellip: '…' }

/** Entities decoded, CDATA unwrapped, tags removed, whitespace collapsed. */
export const cleanText = (raw: string) =>
  raw
    .replace(/<!\[CDATA\[([\s\S]*?)\]\]>/g, '$1')
    .replace(/<[^>]*>/g, ' ')
    .replace(/&(#x?[0-9a-f]+|[a-z]+);/gi, (whole, code: string) => {
      if (code[0] === '#') {
        const n = code[1].toLowerCase() === 'x' ? parseInt(code.slice(2), 16) : parseInt(code.slice(1), 10)
        return Number.isFinite(n) && n > 0 && n < 0x110000 ? String.fromCodePoint(n) : ''
      }
      return ENTITIES[code.toLowerCase()] ?? whole
    })
    .replace(/\s+/g, ' ')
    .trim()

const tag = (block: string, name: string) => {
  const m = new RegExp(`<${name}(?:\\s[^>]*)?>([\\s\\S]*?)</${name}>`, 'i').exec(block)
  return m ? m[1] : ''
}

/** An Atom <link href="..."/>, preferring rel="alternate". */
const atomLink = (block: string) => {
  const links = [...block.matchAll(/<link\b([^>]*)>/gi)].map((m) => m[1])
  const pick = links.find((l) => /rel=["']alternate["']/i.test(l)) ?? links.find((l) => !/rel=/i.test(l)) ?? links[0]
  return pick ? /href=["']([^"']+)["']/i.exec(pick)?.[1] ?? '' : ''
}

const httpUrl = (value: string) => {
  try {
    const url = new URL(cleanText(value))
    return url.protocol === 'https:' || url.protocol === 'http:' ? url.toString() : ''
  } catch {
    return ''
  }
}

/** The newest `limit` items of a feed. An unreadable feed gives an empty list. */
export function parseFeed(xml: string, limit = 20): NewsItem[] {
  const atom = /<feed[\s>]/i.test(xml.slice(0, 2000)) && !/<rss[\s>]/i.test(xml.slice(0, 2000))
  const feedTitle = cleanText(tag(xml.replace(/<(item|entry)[\s>][\s\S]*$/i, ''), 'title'))
  const blocks = [...xml.matchAll(atom ? /<entry[\s>][\s\S]*?<\/entry>/gi : /<item[\s>][\s\S]*?<\/item>/gi)].map((m) => m[0])
  const items: NewsItem[] = []
  for (const block of blocks) {
    const title = cleanText(tag(block, 'title'))
    const link = httpUrl(atom ? atomLink(block) : tag(block, 'link') || tag(block, 'guid'))
    if (!title || !link) continue
    const date = cleanText(atom ? tag(block, 'updated') || tag(block, 'published') : tag(block, 'pubDate') || tag(block, 'dc:date'))
    const at = Date.parse(date)
    const source = cleanText(tag(block, 'source')) || feedTitle
    items.push({ title, link, at: Number.isFinite(at) ? at : 0, source })
  }
  // Newest first; a feed with no dates keeps its own order.
  return items.sort((a, b) => b.at - a.at).slice(0, limit)
}
