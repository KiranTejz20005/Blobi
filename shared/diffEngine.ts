import type { DiffHunk, DiffLine, FileDiff } from './types/diff'

export const DIFF_MAX_BYTES = 200 * 1024
export const DIFF_MAX_LINES = 4000
const DIFF_MAX_CELLS = 1_000_000
const CONTEXT = 3

export function fileName(path: string): string {
  const cleaned = path.replace(/[\\/]+$/, '')
  const idx = Math.max(cleaned.lastIndexOf('\\'), cleaned.lastIndexOf('/'))
  return idx >= 0 ? cleaned.slice(idx + 1) : cleaned
}

function splitLines(text: string): string[] {
  const parts = text.replace(/\r\n/g, '\n').split('\n')
  if (parts[parts.length - 1] === '') parts.pop()
  return parts
}

function countFallback(oldText: string, newText: string, path: string, sessionId = ''): FileDiff {
  const oldLines = oldText.split('\n')
  const newLines = newText.split('\n')
  const oldSet = new Set(oldLines)
  const newSet = new Set(newLines)
  const added = newLines.filter((l) => l !== '' && !oldSet.has(l)).length
  const removed = oldLines.filter((l) => l !== '' && !newSet.has(l)).length
  return {
    id: `diff-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    sessionId,
    path,
    fileName: fileName(path),
    added,
    removed,
    hunks: [],
    tooLarge: true,
    isNewFile: false,
    timestamp: Date.now(),
  }
}

function buildDiffLines(oldLines: string[], newLines: string[]): DiffLine[] {
  const m = oldLines.length
  const n = newLines.length
  const w = n + 1
  const dp = new Uint16Array((m + 1) * w)

  for (let i = 1; i <= m; i++) {
    for (let j = 1; j <= n; j++) {
      dp[i * w + j] =
        oldLines[i - 1] === newLines[j - 1]
          ? dp[(i - 1) * w + j - 1] + 1
          : Math.max(dp[(i - 1) * w + j], dp[i * w + j - 1])
    }
  }

  const matches: [number, number][] = []
  let i = m
  let j = n
  while (i > 0 && j > 0) {
    if (oldLines[i - 1] === newLines[j - 1]) {
      matches.push([i - 1, j - 1])
      i--
      j--
    } else if (dp[(i - 1) * w + j] >= dp[i * w + j - 1]) {
      i--
    } else {
      j--
    }
  }
  matches.reverse()

  const result: DiffLine[] = []
  let prevOld = -1
  let prevNew = -1
  const removedLine = (k: number): DiffLine => ({ kind: 'removed', text: oldLines[k], origLine: k + 1, newLine: -1 })
  const addedLine = (k: number): DiffLine => ({ kind: 'added', text: newLines[k], origLine: -1, newLine: k + 1 })

  for (const [oi, ni] of matches) {
    for (let k = prevOld + 1; k < oi; k++) result.push(removedLine(k))
    for (let k = prevNew + 1; k < ni; k++) result.push(addedLine(k))
    result.push({ kind: 'context', text: oldLines[oi], origLine: oi + 1, newLine: ni + 1 })
    prevOld = oi
    prevNew = ni
  }
  for (let k = prevOld + 1; k < m; k++) result.push(removedLine(k))
  for (let k = prevNew + 1; k < n; k++) result.push(addedLine(k))
  return result
}

function buildHunks(lines: DiffLine[], context: number): DiffHunk[] {
  const merged: [number, number][] = []
  lines.forEach((line, idx) => {
    if (line.kind === 'context') return
    const start = Math.max(0, idx - context)
    const end = Math.min(lines.length - 1, idx + context)
    const last = merged[merged.length - 1]
    if (last && start <= last[1] + 1) last[1] = Math.max(last[1], end)
    else merged.push([start, end])
  })

  return merged.map(([start, end]) => {
    const hunkLines = lines.slice(start, end + 1)
    return {
      origStart: hunkLines.find((l) => l.origLine > 0)?.origLine ?? 1,
      newStart: hunkLines.find((l) => l.newLine > 0)?.newLine ?? 1,
      lines: hunkLines,
    }
  })
}

export function fromEdit(oldText: string, newText: string, path: string, sessionId = ''): FileDiff {
  const enc = new TextEncoder()
  if (enc.encode(oldText).length + enc.encode(newText).length > DIFF_MAX_BYTES) {
    return countFallback(oldText, newText, path, sessionId)
  }
  const oldLines = splitLines(oldText)
  const newLines = splitLines(newText)
  if (oldLines.length + newLines.length > DIFF_MAX_LINES) {
    return countFallback(oldText, newText, path, sessionId)
  }
  if (oldLines.length * newLines.length > DIFF_MAX_CELLS) {
    return countFallback(oldText, newText, path, sessionId)
  }

  const flat = buildDiffLines(oldLines, newLines)
  let added = 0
  let removed = 0
  for (const l of flat) {
    if (l.kind === 'added') added++
    else if (l.kind === 'removed') removed++
  }

  return {
    id: `diff-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    sessionId,
    path,
    fileName: fileName(path),
    added,
    removed,
    hunks: buildHunks(flat, CONTEXT),
    tooLarge: false,
    isNewFile: false,
    timestamp: Date.now(),
  }
}

export function fromNew(content: string, path: string, sessionId = ''): FileDiff {
  const enc = new TextEncoder()
  if (enc.encode(content).length > DIFF_MAX_BYTES) {
    const lineCount = content.split('\n').length
    return {
      id: `diff-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      sessionId,
      path,
      fileName: fileName(path),
      added: lineCount,
      removed: 0,
      hunks: [],
      tooLarge: true,
      isNewFile: true,
      timestamp: Date.now(),
    }
  }

  const lines = splitLines(content)
  if (lines.length > DIFF_MAX_LINES) {
    return {
      id: `diff-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      sessionId,
      path,
      fileName: fileName(path),
      added: lines.length,
      removed: 0,
      hunks: [],
      tooLarge: true,
      isNewFile: true,
      timestamp: Date.now(),
    }
  }

  const diffLines: DiffLine[] = lines.map((text, i) => ({
    kind: 'added',
    text,
    origLine: -1,
    newLine: i + 1,
  }))

  return {
    id: `diff-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    sessionId,
    path,
    fileName: fileName(path),
    added: diffLines.length,
    removed: 0,
    hunks: diffLines.length ? [{ origStart: 0, newStart: 1, lines: diffLines }] : [],
    tooLarge: false,
    isNewFile: true,
    timestamp: Date.now(),
  }
}

/**
 * Universal parser that extracts a FileDiff from Claude Code, Cursor, or Antigravity tool payloads.
 */
export function buildFileDiff(
  tool: string,
  input: Record<string, unknown> | undefined,
  sessionId = '',
): FileDiff | null {
  if (!input) return null
  const str = (v: unknown): string | null => (typeof v === 'string' ? v : null)
  const path = str(input.file_path) ?? str(input.path) ?? str(input.Path) ?? str(input.filepath)

  // 1. Claude Code / Cursor: Edit
  if (tool === 'Edit') {
    const oldText = str(input.old_string)
    const newText = str(input.new_string)
    if (oldText == null || newText == null || path == null) return null
    if (!oldText && !newText) return null
    const d = fromEdit(oldText, newText, path, sessionId)
    return d.added > 0 || d.removed > 0 ? d : null
  }

  // 2. Claude Code: MultiEdit
  if (tool === 'MultiEdit') {
    const edits = input.edits
    if (path == null || !Array.isArray(edits) || edits.length === 0) return null
    let added = 0
    let removed = 0
    let tooLarge = false
    const hunks: DiffHunk[] = []
    for (const edit of edits) {
      if (!edit || typeof edit !== 'object') continue
      const e = edit as Record<string, unknown>
      const oldText = str(e.old_string)
      const newText = str(e.new_string)
      if (oldText == null || newText == null) continue
      const d = fromEdit(oldText, newText, path, sessionId)
      added += d.added
      removed += d.removed
      hunks.push(...d.hunks)
      if (d.tooLarge) tooLarge = true
    }
    if (added === 0 && removed === 0) return null
    return {
      id: `diff-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      sessionId,
      path,
      fileName: fileName(path),
      added,
      removed,
      hunks,
      tooLarge,
      isNewFile: false,
      timestamp: Date.now(),
    }
  }

  // 3. Write
  if (tool === 'Write' || tool === 'write_file') {
    const content = str(input.content) ?? str(input.Content)
    if (path == null || !content) return null
    const d = fromNew(content, path, sessionId)
    return d.added > 0 || d.removed > 0 ? d : null
  }

  // 4. Antigravity edit_file: Target -> Replacement
  if (tool === 'edit_file') {
    const target = str(input.Target)
    const replacement = str(input.Replacement)
    if (target == null || replacement == null || path == null) return null
    const d = fromEdit(target, replacement, path, sessionId)
    return d.added > 0 || d.removed > 0 ? d : null
  }

  return null
}
