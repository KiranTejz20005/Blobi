import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import * as net from 'node:net'
import type { AgentChatMessage } from './agents'

export interface ActiveClaudeSession {
  pid: number
  sessionId: string
  cwd: string
  messagingSocketPath: string
  peerToken: string
  updatedAt: number
}

/**
 * Discovers active Claude Code sessions on this machine from ~/.claude/sessions/
 */
export function getActiveClaudeSessions(): ActiveClaudeSession[] {
  const sessionsDir = join(homedir(), '.claude', 'sessions')
  if (!existsSync(sessionsDir)) return []

  const active: ActiveClaudeSession[] = []
  try {
    const files = readdirSync(sessionsDir)
    const jsonFiles = files.filter((f) => f.endsWith('.json'))

    for (const jf of jsonFiles) {
      try {
        const content = JSON.parse(readFileSync(join(sessionsDir, jf), 'utf8'))
        if (!content || !content.messagingSocketPath || !content.sessionId) continue

        // Locate companion key file: <pid>.<hash>.key
        const pidPrefix = `${content.pid}.`
        const keyFile = files.find((f) => f.startsWith(pidPrefix) && f.endsWith('.key'))
        let peerToken = ''
        if (keyFile) {
          try {
            const keyContent = JSON.parse(readFileSync(join(sessionsDir, keyFile), 'utf8'))
            peerToken = keyContent.peerToken || ''
          } catch {}
        }

        active.push({
          pid: Number(content.pid),
          sessionId: String(content.sessionId),
          cwd: String(content.cwd || ''),
          messagingSocketPath: String(content.messagingSocketPath),
          peerToken,
          updatedAt: Number(content.updatedAt || content.startedAt || 0),
        })
      } catch {}
    }
  } catch {}

  return active.sort((a, b) => b.updatedAt - a.updatedAt)
}

/**
 * Finds the matching active Claude session by sessionId or cwd or fallback to newest
 */
export function findActiveClaudeSession(sessionId?: string, cwd?: string): ActiveClaudeSession | null {
  const all = getActiveClaudeSessions()
  if (!all.length) return null

  if (sessionId) {
    const cleanId = sessionId.replace(/^claude:/, '').trim().toLowerCase()
    const match = all.find((s) => s.sessionId.toLowerCase() === cleanId)
    if (match) return match
  }

  if (cwd) {
    const norm = cwd.toLowerCase().replace(/\\/g, '/')
    const match = all.find((s) => s.cwd.toLowerCase().replace(/\\/g, '/') === norm)
    if (match) return match
  }

  return all[0] || null
}

/**
 * Sends a user message frame into Claude Code's running session via its native IPC named pipe / socket.
 */
export async function sendToClaudeSocket(session: ActiveClaudeSession, text: string): Promise<boolean> {
  return new Promise<boolean>((resolve) => {
    let resolved = false
    const finish = (ok: boolean) => {
      if (!resolved) {
        resolved = true
        resolve(ok)
      }
    }

    try {
      const client = net.connect(session.messagingSocketPath, () => {
        let payload = ''
        // 1. Auth frame (required by Claude Code inbox protocol)
        if (session.peerToken) {
          payload += JSON.stringify({ type: 'auth', token: session.peerToken }) + '\n'
        }

        // 2. User message frame (atomic wire format verified against Claude Code inbox engine)
        payload +=
          JSON.stringify({
            type: 'user',
            message: {
              role: 'user',
              content: text,
            },
          }) + '\n'

        client.write(payload, () => {
          setTimeout(() => {
            try {
              client.end()
            } catch {}
            finish(true)
          }, 150)
        })
      })

      client.on('error', () => {
        finish(false)
      })

      // Safety timeout
      setTimeout(() => {
        try {
          client.destroy()
        } catch {}
        finish(false)
      }, 3000)
    } catch {
      finish(false)
    }
  })
}

/**
 * Extracts real-time chat transcript from Claude Code's session jsonl file.
 */
export function getClaudeTranscript(sessionId: string): AgentChatMessage[] {
  const cleanId = sessionId.replace(/^claude:/, '').trim()
  const projectsDir = join(homedir(), '.claude', 'projects')
  if (!existsSync(projectsDir)) return []

  try {
    const projectFolders = readdirSync(projectsDir)
    let targetFile = ''

    for (const folder of projectFolders) {
      const candidate = join(projectsDir, folder, `${cleanId}.jsonl`)
      if (existsSync(candidate)) {
        targetFile = candidate
        break
      }
    }

    if (!targetFile) return []

    const lines = readFileSync(targetFile, 'utf8').split('\n').filter(Boolean)
    const msgs: AgentChatMessage[] = []

    for (let i = 0; i < lines.length; i++) {
      try {
        const row = JSON.parse(lines[i])
        const time = row.timestamp ? new Date(row.timestamp).getTime() : Date.now()

        if (row.type === 'user' && row.message) {
          let text = ''
          if (typeof row.message.content === 'string') {
            text = row.message.content
          } else if (Array.isArray(row.message.content)) {
            text = row.message.content
              .filter((c: any) => c && c.type === 'text' && typeof c.text === 'string')
              .map((c: any) => c.text)
              .join('\n')
          }
          if (text && !text.startsWith('<system-reminder>')) {
            // If it came from another Claude session notice, format cleanly
            const cleanText = text.replace(/^Another Claude session sent a message:\s*/, '').trim()
            if (cleanText) {
              msgs.push({
                id: `claude-${cleanId}-${row.uuid || i}-u`,
                role: 'user',
                text: cleanText,
                timestamp: time,
              })
            }
          }
        } else if (row.type === 'assistant' && row.message) {
          let text = ''
          if (typeof row.message.content === 'string') {
            text = row.message.content
          } else if (Array.isArray(row.message.content)) {
            for (const c of row.message.content) {
              if (c && c.type === 'text' && typeof c.text === 'string' && c.text.trim()) {
                text += (text ? '\n\n' : '') + c.text.trim()
              } else if (c && c.type === 'tool_use') {
                const toolName = c.name || 'Tool'
                if (toolName === 'AskUserQuestion') {
                  const qArray = c.input?.questions
                  if (Array.isArray(qArray) && qArray[0]?.question) {
                    msgs.push({
                      id: `claude-${cleanId}-${c.id || i}-q`,
                      role: 'tool',
                      text: `Question: ${qArray[0].question}`,
                      timestamp: time,
                    })
                  }
                } else {
                  const pick = c.input?.command || c.input?.file_path || c.input?.path || toolName
                  msgs.push({
                    id: `claude-${cleanId}-${c.id || i}-t`,
                    role: 'tool',
                    text: `${toolName}: ${typeof pick === 'string' ? pick.slice(0, 80) : toolName}`,
                    timestamp: time,
                  })
                }
              }
            }
          }
          if (text) {
            msgs.push({
              id: `claude-${cleanId}-${row.uuid || i}-a`,
              role: 'assistant',
              text: text.trim(),
              timestamp: time,
            })
          }
        }
      } catch {}
    }

    return msgs.slice(-100)
  } catch {
    return []
  }
}

