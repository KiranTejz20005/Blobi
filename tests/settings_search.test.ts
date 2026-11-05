import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { SETTINGS_INDEX, searchSettings } from '../renderer/components/settings/search.ts'

const label = (id: string) => ({ notch: 'Home', widgets: 'Widgets', companion: 'Companion', layout: 'Look', general: 'General', usage: 'Screen time', phone: 'Phone Remote', account: 'Account & Pro' })[id] ?? id

/** Every file under components/settings, as one string. */
const read = (dir: string): string =>
  readdirSync(dir, { withFileTypes: true })
    .map((entry) => (entry.isDirectory() ? read(join(dir, entry.name)) : /\.(tsx|ts)$/.test(entry.name) ? readFileSync(join(dir, entry.name), 'utf8') : ''))
    .join('\n')
const source = read(join(import.meta.dirname, '..', 'renderer', 'components', 'settings'))

test('every search result that points at a row points at one that exists', () => {
  for (const entry of SETTINGS_INDEX) {
    if (!entry.id) continue
    assert.ok(source.includes(`id="${entry.id}"`), `the search lists "${entry.title}" as #${entry.id}, but no row has that id`)
  }
})

test('no two entries share an id', () => {
  const ids = SETTINGS_INDEX.flatMap((e) => (e.id ? [e.id] : []))
  assert.equal(new Set(ids).size, ids.length)
})

test('a title that starts with the word comes before one that only has it in its keywords', () => {
  const results = searchSettings('theme', label)
  assert.equal(results[0].id, 'theme')
})

test('every word has to match, in any order', () => {
  assert.ok(searchSettings('calendar link', label).some((e) => e.id === 'opt-events'))
  assert.equal(searchSettings('calendar zzzz', label).length, 0)
})

test('keywords find a setting by what it does, and accents do not matter', () => {
  assert.ok(searchSettings('startup', label).some((e) => e.id === 'start-with-windows'))
  assert.ok(searchSettings('rosé', label).some((e) => e.id === 'theme'))
  assert.ok(searchSettings('ROSE', label).some((e) => e.id === 'theme'))
})

test('an empty or blank query finds nothing', () => {
  assert.deepEqual(searchSettings('', label), [])
  assert.deepEqual(searchSettings('   ', label), [])
})

test('the section name counts as a word', () => {
  assert.ok(searchSettings('look text', label).some((e) => e.id === 'text-size'))
})
