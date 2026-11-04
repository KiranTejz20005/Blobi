import { test } from 'node:test';
import assert from 'node:assert/strict';
import { INITIAL_SHELF_ITEMS, filterShelfItems, getCategoryCounts } from './shelfItems.ts';

test('filterShelfItems matches query in title, subtitle, snippet, or app', () => {
  // Query for M83 music
  const musicResults = filterShelfItems(INITIAL_SHELF_ITEMS, 'M83');
  assert.ok(musicResults.length >= 1);
  assert.equal(musicResults[0].id, 'now-playing-m83');

  // Query for Pomodoro
  const focusResults = filterShelfItems(INITIAL_SHELF_ITEMS, 'Pomodoro');
  assert.ok(focusResults.length >= 1);
  assert.equal(focusResults[0].id, 'focus-pomodoro-sprint');

  // Query for Claude Code
  const aiResults = filterShelfItems(INITIAL_SHELF_ITEMS, 'Claude');
  assert.ok(aiResults.length >= 1);
  assert.equal(aiResults[0].id, 'ai-agent-telemetry');

  // Query for Telemetry
  const telemetryResults = filterShelfItems(INITIAL_SHELF_ITEMS, 'Hardware Telemetry');
  assert.ok(telemetryResults.length >= 1);
  assert.equal(telemetryResults[0].app, 'Blobi System');
});

test('filterShelfItems supports category and starred filtering', () => {
  // Filter by music category
  const music = filterShelfItems(INITIAL_SHELF_ITEMS, '', 'music');
  assert.ok(music.length >= 2);
  music.forEach(m => assert.equal(m.category, 'music'));

  // Filter by widgets category
  const widgets = filterShelfItems(INITIAL_SHELF_ITEMS, '', 'widgets');
  assert.ok(widgets.length >= 3);
  widgets.forEach(w => assert.equal(w.category, 'widgets'));

  // Filter by starred only
  const starred = filterShelfItems(INITIAL_SHELF_ITEMS, '', 'all', true);
  assert.ok(starred.length >= 1);
  starred.forEach(s => assert.equal(s.starred, true));

  // Combined search and category
  const lyricSearch = filterShelfItems(INITIAL_SHELF_ITEMS, 'LRCLIB', 'music');
  assert.ok(lyricSearch.length >= 1);
});

test('getCategoryCounts calculates counts for all categories', () => {
  const counts = getCategoryCounts(INITIAL_SHELF_ITEMS);
  assert.equal(counts.all, INITIAL_SHELF_ITEMS.length);
  assert.ok(counts.home > 0);
  assert.ok(counts.music > 0);
  assert.ok(counts.focus > 0);
  assert.ok(counts.shelf > 0);
  assert.ok(counts.widgets > 0);
});
