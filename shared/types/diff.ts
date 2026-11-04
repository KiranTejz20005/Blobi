export type DiffKind = 'context' | 'added' | 'removed'

export interface DiffLine {
  kind: DiffKind
  text: string
  /** 1-based original line number, or -1 for additions */
  origLine: number
  /** 1-based new line number, or -1 for deletions */
  newLine: number
}

export interface DiffHunk {
  origStart: number
  newStart: number
  lines: DiffLine[]
}

export interface FileDiff {
  id: string
  sessionId: string
  path: string
  fileName: string
  added: number
  removed: number
  hunks: DiffHunk[]
  tooLarge: boolean
  isNewFile: boolean
  timestamp: number
}
