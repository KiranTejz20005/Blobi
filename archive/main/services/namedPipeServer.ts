/**
 * Universal Named Pipe / Unix Domain Socket Hook Relay Server.
 */
import net from 'net'
import fs from 'fs'
import {
  PIPE_PATH,
  handlePipeMessage,
  configurePipeHandlers,
  type PipeAgentResponder,
  type PipeServerHandlers,
} from '../../shared/pipe'

export { PIPE_PATH, handlePipeMessage, configurePipeHandlers }

let server: net.Server | null = null

export function startNamedPipeServer(handlers?: PipeServerHandlers): net.Server {
  if (handlers) configurePipeHandlers(handlers)
  if (server) return server

  // Clean up stale POSIX socket file if necessary
  if (process.platform !== 'win32' && fs.existsSync(PIPE_PATH)) {
    try {
      fs.unlinkSync(PIPE_PATH)
    } catch (e) {
      console.warn('[NamedPipe] Could not unlink existing socket:', e)
    }
  }

  server = net.createServer((socket) => {
    let buffer = ''

    const pipeResponder: PipeAgentResponder = {
      reply: (body) => {
        if (!socket.destroyed) {
          try {
            socket.write(JSON.stringify(body) + '\n')
          } catch {}
        }
      },
      onClose: (cb) => {
        socket.on('close', cb)
      },
    }

    socket.on('data', (chunk) => {
      buffer += chunk.toString('utf8')
      const lines = buffer.split('\n')
      // Keep last incomplete chunk in buffer
      buffer = lines.pop() ?? ''

      for (const line of lines) {
        const trimmed = line.trim()
        if (!trimmed) continue

        try {
          const payload = JSON.parse(trimmed)
          handlePipeMessage(payload, socket, pipeResponder)
        } catch (err: any) {
          if (!socket.destroyed) {
            socket.write(JSON.stringify({ error: 'Invalid JSON', message: err?.message }) + '\n')
          }
        }
      }
    })

    socket.on('error', (err) => {
      console.warn('[NamedPipe] Client socket error:', err.message)
    })
  })

  server.on('error', (err) => {
    console.error('[NamedPipe] Server error:', err)
  })

  try {
    server.listen(PIPE_PATH, () => {
      console.log(`[NamedPipe] Listening on ${PIPE_PATH}`)
    })
  } catch (err) {
    console.error('[NamedPipe] Failed to bind pipe:', err)
  }

  return server
}

export function stopNamedPipeServer() {
  if (server) {
    server.close()
    server = null
    if (process.platform !== 'win32' && fs.existsSync(PIPE_PATH)) {
      try {
        fs.unlinkSync(PIPE_PATH)
      } catch {}
    }
  }
}
