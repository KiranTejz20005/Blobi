import { describe, it } from 'node:test'
import assert from 'node:assert'
import { cleanText, parseFeed } from '../shared/rss.ts'

describe('RSS reader', () => {
  it('reads RSS items, newest first, decoding entities and CDATA', () => {
    const xml = `<?xml version="1.0"?><rss version="2.0"><channel><title>World News</title>
      <item><title><![CDATA[Older & quieter]]></title><link>https://example.com/a</link><pubDate>Tue, 01 Jan 2030 10:00:00 GMT</pubDate></item>
      <item><title>Newer &amp; louder</title><link>https://example.com/b</link><pubDate>Wed, 02 Jan 2030 10:00:00 GMT</pubDate></item>
    </channel></rss>`
    const items = parseFeed(xml)
    assert.deepStrictEqual(items.map((i) => i.title), ['Newer & louder', 'Older & quieter'])
    assert.strictEqual(items[0].source, 'World News')
    assert.strictEqual(items[0].at, Date.UTC(2030, 0, 2, 10))
  })

  it('reads Atom entries and their alternate link', () => {
    const xml = `<feed xmlns="http://www.w3.org/2005/Atom"><title>Blog</title>
      <entry><title>Post</title><link rel="self" href="https://example.com/self"/><link rel="alternate" href="https://example.com/post"/><updated>2030-01-02T10:00:00Z</updated></entry></feed>`
    const [item] = parseFeed(xml)
    assert.strictEqual(item.link, 'https://example.com/post')
    assert.strictEqual(item.source, 'Blog')
  })

  it('drops items whose link is not http(s), and items with no title', () => {
    const xml = `<rss><channel><title>T</title>
      <item><title>Bad</title><link>javascript:alert(1)</link></item>
      <item><title></title><link>https://example.com/x</link></item>
      <item><title>Good</title><link>https://example.com/g</link></item></channel></rss>`
    assert.deepStrictEqual(parseFeed(xml).map((i) => i.title), ['Good'])
  })

  it('strips markup and numeric entities from text', () => {
    assert.strictEqual(cleanText('<b>Hi</b>&nbsp;there &#8217;s &#x41;'), 'Hi there ’s A')
  })

  it('gives an empty list for something that is not a feed', () => {
    assert.deepStrictEqual(parseFeed('<html><body>nope</body></html>'), [])
  })

  it('respects the limit', () => {
    const items = Array.from({ length: 30 }, (_, i) => `<item><title>N${i}</title><link>https://example.com/${i}</link></item>`).join('')
    assert.strictEqual(parseFeed(`<rss><channel><title>T</title>${items}</channel></rss>`, 5).length, 5)
  })
})
