import { createRequire } from 'node:module'
import fs from 'fs'
import path from 'path'
import os from 'os'
import { randomUUID } from 'crypto'

const req = createRequire(import.meta.url)

export interface CompanionTask {
  id: string
  title: string
  done: boolean
  createdAt: number
  completedAt?: number
  priority?: 'low' | 'normal' | 'high'
}

export interface CompanionComment {
  id: string
  text: string
  createdAt: number
  pinned?: boolean
}

export interface DesktopCompanionItem {
  id: string
  name: string
  avatar: string
  role?: string
  x: number
  y: number
  tasks: CompanionTask[]
  comments: CompanionComment[]
  activeBubble?: string
  isDocked: boolean
  createdAt: number
  updatedAt: number
}

interface CompanionsFile {
  version: 1
  companions: DesktopCompanionItem[]
}

let customStorePath: string | null = null
let inMemoryData: CompanionsFile | null = null

export const setStorePathForTesting = (p: string | null) => {
  customStorePath = p
  inMemoryData = null
}

const getStoreFile = () => {
  if (customStorePath) return customStorePath
  let dir = ''
  if (process.versions?.electron) {
    try {
      const electron = req('electron')
      if (typeof electron === 'object' && electron?.app?.getPath) {
        dir = electron.app.getPath('userData')
      }
    } catch {
      dir = ''
    }
  }
  if (!dir) {
    dir = path.join(os.tmpdir(), 'notchforyou-companions')
  }
  return path.join(dir, 'desktop-companions.json')
}

const defaultPrimaryCompanion = (): DesktopCompanionItem => ({
  id: 'primary',
  name: 'Mochi',
  avatar: 'mochi',
  role: 'Desktop Pal',
  x: 200,
  y: 200,
  tasks: [
    {
      id: randomUUID(),
      title: 'Drag me anywhere on your screen!',
      done: false,
      createdAt: Date.now(),
      priority: 'normal',
    },
    {
      id: randomUUID(),
      title: 'Click + to assign me a new task',
      done: false,
      createdAt: Date.now(),
      priority: 'high',
    },
  ],
  comments: [
    {
      id: randomUUID(),
      text: 'Hi! I am your desktop buddy. Drag me around!',
      createdAt: Date.now(),
      pinned: true,
    },
  ],
  activeBubble: 'Hi! I am your desktop buddy. Drag me around!',
  isDocked: false,
  createdAt: Date.now(),
  updatedAt: Date.now(),
})

const loadStore = (): CompanionsFile => {
  if (inMemoryData) return inMemoryData
  const filePath = getStoreFile()
  try {
    if (fs.existsSync(filePath)) {
      const raw = fs.readFileSync(filePath, 'utf8')
      const parsed = JSON.parse(raw) as CompanionsFile
      if (parsed && parsed.version === 1 && Array.isArray(parsed.companions)) {
        inMemoryData = parsed
        return inMemoryData
      }
    }
  } catch (err) {
    console.error('Failed to parse desktop-companions.json, initializing fresh store', err)
  }

  // Initial defaults
  inMemoryData = {
    version: 1,
    companions: [defaultPrimaryCompanion()],
  }
  persistStore()
  return inMemoryData
}

const persistStore = () => {
  if (!inMemoryData) return
  const filePath = getStoreFile()
  const tempFile = `${filePath}.tmp`
  try {
    fs.mkdirSync(path.dirname(filePath), { recursive: true })
    fs.writeFileSync(tempFile, JSON.stringify(inMemoryData, null, 2), 'utf8')
    fs.renameSync(tempFile, filePath)
  } catch (err) {
    console.error('Failed to write desktop-companions.json', err)
  }
}

export function getAllCompanions(): DesktopCompanionItem[] {
  const store = loadStore()
  return [...store.companions]
}

export function getCompanion(id: string): DesktopCompanionItem | null {
  const store = loadStore()
  return store.companions.find((c) => c.id === id) || null
}

export function createCompanion(params: {
  name?: string
  avatar?: string
  role?: string
  x?: number
  y?: number
}): DesktopCompanionItem {
  const store = loadStore()
  const avatar = params.avatar || 'bun'
  const name =
    params.name ||
    avatar.charAt(0).toUpperCase() + avatar.slice(1)

  const newCompanion: DesktopCompanionItem = {
    id: `comp_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
    name,
    avatar,
    role: params.role || 'Companion',
    x: typeof params.x === 'number' ? params.x : 250,
    y: typeof params.y === 'number' ? params.y : 250,
    tasks: [],
    comments: [
      {
        id: randomUUID(),
        text: `Hello! I'm ${name}. Assign me a task!`,
        createdAt: Date.now(),
        pinned: true,
      },
    ],
    activeBubble: `Hello! I'm ${name}. Assign me a task!`,
    isDocked: false,
    createdAt: Date.now(),
    updatedAt: Date.now(),
  }

  store.companions.push(newCompanion)
  persistStore()
  return newCompanion
}

export function updateCompanion(
  id: string,
  updates: Partial<DesktopCompanionItem>
): DesktopCompanionItem | null {
  const store = loadStore()
  const item = store.companions.find((c) => c.id === id)
  if (!item) return null

  Object.assign(item, updates, { updatedAt: Date.now() })
  persistStore()
  return item
}

export function deleteCompanion(id: string): boolean {
  const store = loadStore()
  const index = store.companions.findIndex((c) => c.id === id)
  if (index === -1) return false
  store.companions.splice(index, 1)
  persistStore()
  return true
}

export function addTask(
  companionId: string,
  title: string,
  priority: 'low' | 'normal' | 'high' = 'normal'
): CompanionTask | null {
  const companion = getCompanion(companionId)
  if (!companion) return null

  const task: CompanionTask = {
    id: randomUUID(),
    title: title.trim(),
    done: false,
    createdAt: Date.now(),
    priority,
  }

  companion.tasks.unshift(task)
  companion.updatedAt = Date.now()
  persistStore()
  return task
}

export function toggleTask(
  companionId: string,
  taskId: string
): CompanionTask | null {
  const companion = getCompanion(companionId)
  if (!companion) return null

  const task = companion.tasks.find((t) => t.id === taskId)
  if (!task) return null

  task.done = !task.done
  task.completedAt = task.done ? Date.now() : undefined
  companion.updatedAt = Date.now()
  persistStore()
  return task
}

export function deleteTask(companionId: string, taskId: string): boolean {
  const companion = getCompanion(companionId)
  if (!companion) return false

  const index = companion.tasks.findIndex((t) => t.id === taskId)
  if (index === -1) return false

  companion.tasks.splice(index, 1)
  companion.updatedAt = Date.now()
  persistStore()
  return true
}

export function addComment(
  companionId: string,
  text: string,
  pin = false
): CompanionComment | null {
  const companion = getCompanion(companionId)
  if (!companion) return null

  if (pin) {
    for (const c of companion.comments) {
      c.pinned = false
    }
  }

  const comment: CompanionComment = {
    id: randomUUID(),
    text: text.trim(),
    createdAt: Date.now(),
    pinned: pin,
  }

  companion.comments.unshift(comment)
  if (pin) {
    companion.activeBubble = comment.text
  }
  companion.updatedAt = Date.now()
  persistStore()
  return comment
}

export function deleteComment(companionId: string, commentId: string): boolean {
  const companion = getCompanion(companionId)
  if (!companion) return false

  const index = companion.comments.findIndex((c) => c.id === commentId)
  if (index === -1) return false

  const wasPinned = companion.comments[index].pinned
  companion.comments.splice(index, 1)

  if (wasPinned) {
    const nextPinned = companion.comments.find((c) => c.pinned)
    companion.activeBubble = nextPinned ? nextPinned.text : ''
  }

  companion.updatedAt = Date.now()
  persistStore()
  return true
}

export function pinComment(
  companionId: string,
  commentId: string | null
): CompanionComment | null {
  const companion = getCompanion(companionId)
  if (!companion) return null

  let pinnedItem: CompanionComment | null = null

  for (const c of companion.comments) {
    if (c.id === commentId) {
      c.pinned = true
      pinnedItem = c
    } else {
      c.pinned = false
    }
  }

  companion.activeBubble = pinnedItem ? pinnedItem.text : ''
  companion.updatedAt = Date.now()
  persistStore()
  return pinnedItem
}

export function updatePosition(companionId: string, x: number, y: number): void {
  const companion = getCompanion(companionId)
  if (!companion) return
  companion.x = Math.round(x)
  companion.y = Math.round(y)
  companion.updatedAt = Date.now()
  persistStore()
}

export function setDocked(companionId: string, isDocked: boolean): void {
  const companion = getCompanion(companionId)
  if (!companion) return
  companion.isDocked = isDocked
  companion.updatedAt = Date.now()
  persistStore()
}

export function resetStoreForTesting(initialCompanions?: DesktopCompanionItem[]): void {
  inMemoryData = {
    version: 1,
    companions: initialCompanions ? [...initialCompanions] : [defaultPrimaryCompanion()],
  }
  persistStore()
}
