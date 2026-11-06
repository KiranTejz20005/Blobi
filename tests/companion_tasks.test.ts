import assert from 'node:assert/strict'
import { test, beforeEach, afterEach } from 'node:test'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import {
  getAllCompanions,
  getCompanion,
  createCompanion,
  updateCompanion,
  deleteCompanion,
  addTask,
  toggleTask,
  deleteTask,
  addComment,
  deleteComment,
  pinComment,
  updatePosition,
  setDocked,
  setStorePathForTesting,
  resetStoreForTesting,
} from '../main/services/companionStore.ts'

const testStoreDir = path.join(os.tmpdir(), `notch-comp-test-${Date.now()}`)
const testStoreFile = path.join(testStoreDir, 'test-companions.json')

beforeEach(() => {
  fs.mkdirSync(testStoreDir, { recursive: true })
  setStorePathForTesting(testStoreFile)
  resetStoreForTesting()
})

afterEach(() => {
  setStorePathForTesting(null)
  try {
    fs.rmSync(testStoreDir, { recursive: true, force: true })
  } catch {
    // Ignore cleanup errors
  }
})

test('1. initializes with default primary companion', () => {
  const companions = getAllCompanions()
  assert.equal(companions.length, 1)
  assert.equal(companions[0].id, 'primary')
  assert.equal(companions[0].name, 'Mochi')
  assert.equal(companions[0].avatar, 'mochi')
  assert.ok(companions[0].tasks.length >= 1)
  assert.ok(companions[0].comments.length >= 1)
  assert.ok(companions[0].activeBubble)
})

test('2. creates multiple distinct companions with custom avatars and coordinates', () => {
  const comp1 = createCompanion({
    name: 'Pip the Bug Hunter',
    avatar: 'pip',
    role: 'QA Specialist',
    x: 450,
    y: 300,
  })

  const comp2 = createCompanion({
    name: 'Bun the Reviewer',
    avatar: 'bun',
    role: 'Code Reviewer',
    x: 900,
    y: 150,
  })

  assert.equal(comp1.avatar, 'pip')
  assert.equal(comp1.name, 'Pip the Bug Hunter')
  assert.equal(comp1.x, 450)
  assert.equal(comp1.y, 300)

  assert.equal(comp2.avatar, 'bun')
  assert.equal(comp2.name, 'Bun the Reviewer')
  assert.equal(comp2.x, 900)
  assert.equal(comp2.y, 150)

  const all = getAllCompanions()
  assert.equal(all.length, 3)
})

test('3. free-hand window position updates across screen coordinates', () => {
  const comp = createCompanion({ name: 'Toasty', avatar: 'toasty', x: 100, y: 100 })
  updatePosition(comp.id, 1420.5, 875.2)

  const updated = getCompanion(comp.id)
  assert.ok(updated)
  assert.equal(updated.x, 1421)
  assert.equal(updated.y, 875)
})

test('4. assigns multiple tasks to a companion with priority and tracks completion', () => {
  const comp = createCompanion({ name: 'Pengu', avatar: 'pengu' })

  const task1 = addTask(comp.id, 'Implement Unit Tests', 'high')
  const task2 = addTask(comp.id, 'Refactor UI Components', 'normal')

  assert.ok(task1)
  assert.ok(task2)
  assert.equal(task1.title, 'Implement Unit Tests')
  assert.equal(task1.priority, 'high')
  assert.equal(task1.done, false)

  const fetched = getCompanion(comp.id)
  assert.ok(fetched)
  assert.equal(fetched.tasks.length, 2)

  // Toggle task completion
  const toggled = toggleTask(comp.id, task1.id)
  assert.ok(toggled)
  assert.equal(toggled.done, true)
  assert.ok(toggled.completedAt)

  // Toggle back to active
  const toggledBack = toggleTask(comp.id, task1.id)
  assert.ok(toggledBack)
  assert.equal(toggledBack.done, false)
  assert.equal(toggledBack.completedAt, undefined)
})

test('5. deletes tasks cleanly from companion', () => {
  const comp = createCompanion({ name: 'Boba', avatar: 'boba' })
  const task = addTask(comp.id, 'Delete me later')
  assert.ok(task)

  const success = deleteTask(comp.id, task.id)
  assert.equal(success, true)

  const refreshed = getCompanion(comp.id)
  assert.ok(refreshed)
  assert.equal(refreshed.tasks.length, 0)
})

test('6. adds comments and pins speech bubble on companion', () => {
  const comp = createCompanion({ name: 'Cloudy', avatar: 'cloudy' })

  const comment1 = addComment(comp.id, 'First remark')
  const comment2 = addComment(comp.id, 'Important milestone completed!', true)

  assert.ok(comment1)
  assert.ok(comment2)
  assert.equal(comment2.pinned, true)

  const refreshed = getCompanion(comp.id)
  assert.ok(refreshed)
  assert.equal(refreshed.activeBubble, 'Important milestone completed!')

  // Pin comment 1 instead
  pinComment(comp.id, comment1.id)
  const afterPin = getCompanion(comp.id)
  assert.ok(afterPin)
  assert.equal(afterPin.activeBubble, 'First remark')
})

test('7. tasks and comments are isolated per companion', () => {
  const mochi = getCompanion('primary')!
  const pip = createCompanion({ name: 'Pip', avatar: 'pip' })

  addTask(mochi.id, 'Mochi Task')
  addTask(pip.id, 'Pip Task 1')
  addTask(pip.id, 'Pip Task 2')

  const mochiUpdated = getCompanion(mochi.id)!
  const pipUpdated = getCompanion(pip.id)!

  assert.ok(mochiUpdated.tasks.some((t) => t.title === 'Mochi Task'))
  assert.ok(!mochiUpdated.tasks.some((t) => t.title.startsWith('Pip')))

  assert.equal(pipUpdated.tasks.length, 2)
  assert.ok(!pipUpdated.tasks.some((t) => t.title === 'Mochi Task'))
})

test('8. persists data to disk and reloads across restarts', () => {
  const comp = createCompanion({ name: 'Persistent Pal', avatar: 'waffle', x: 640, y: 360 })
  addTask(comp.id, 'Persisted Task 1')
  addComment(comp.id, 'Persisted Note', true)

  // Clear in-memory cache to force reading from disk file
  setStorePathForTesting(testStoreFile)

  const reloaded = getCompanion(comp.id)
  assert.ok(reloaded)
  assert.equal(reloaded.name, 'Persistent Pal')
  assert.equal(reloaded.avatar, 'waffle')
  assert.equal(reloaded.x, 640)
  assert.equal(reloaded.y, 360)
  assert.equal(reloaded.tasks.length, 1)
  assert.equal(reloaded.tasks[0].title, 'Persisted Task 1')
  assert.equal(reloaded.activeBubble, 'Persisted Note')
})

test('9. deletes a companion completely', () => {
  const comp = createCompanion({ name: 'Temporary', avatar: 'jelly' })
  assert.ok(getCompanion(comp.id))

  const deleted = deleteCompanion(comp.id)
  assert.equal(deleted, true)
  assert.equal(getCompanion(comp.id), null)
})

