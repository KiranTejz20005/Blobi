/**
 * Named Pipe Constants and Relay Protocol Parser
 */

export const PIPE_PATH =
  process.platform === 'win32'
    ? '\\\\.\\pipe\\notchforyou'
    : '/tmp/notchforyou.sock'

export interface PipeAgentResponder {
  reply: (body: object) => void
  onClose?: (cb: () => void) => void
}

export interface PipeServerHandlers {
  applyAgentEvent?: (event: Record<string, any>, responder: PipeAgentResponder) => void
  applyCursorEvent?: (event: Record<string, any>, responder: PipeAgentResponder) => void
  resolvePendingAgent?: (
    sessionId: string,
    decision: 'allow' | 'deny',
    responseInput?: Record<string, unknown>,
  ) => boolean
  getAgentSessionsSnapshot?: () => any[]
}

let activeHandlers: PipeServerHandlers = {}

export function configurePipeHandlers(handlers: PipeServerHandlers) {
  activeHandlers = { ...activeHandlers, ...handlers }
}

export function handlePipeMessage(
  payload: Record<string, any>,
  socket: { write: (data: string) => void },
  responder: PipeAgentResponder,
) {
  const action = payload.action ?? payload.type

  switch (action) {
    case 'ping':
      socket.write(
        JSON.stringify({
          status: 'ok',
          service: 'notchforyou-pipe',
          pipe: PIPE_PATH,
          version: '1.0.6',
        }) + '\n',
      )
      break

    case 'list':
    case 'get_sessions': {
      const sessions = activeHandlers.getAgentSessionsSnapshot?.() ?? []
      socket.write(JSON.stringify({ success: true, sessions }) + '\n')
      break
    }

    case 'approve':
    case 'decision': {
      const sessionId = String(payload.session_id ?? '')
      const decision = payload.decision === 'deny' ? 'deny' : 'allow'
      const input = payload.input as Record<string, unknown> | undefined
      const resolved = activeHandlers.resolvePendingAgent
        ? activeHandlers.resolvePendingAgent(sessionId, decision, input)
        : false
      socket.write(JSON.stringify({ success: resolved, sessionId, decision }) + '\n')
      break
    }

    case 'cursor_event':
      if (activeHandlers.applyCursorEvent) {
        activeHandlers.applyCursorEvent(payload, responder)
      } else {
        responder.reply({ continue: true, permission: 'allow' })
      }
      break

    case 'agent_event':
    default:
      if (payload.session_id || payload.hook_event_name) {
        if (activeHandlers.applyAgentEvent) {
          activeHandlers.applyAgentEvent(payload, responder)
        } else {
          responder.reply({ status: 'received' })
        }
      } else {
        socket.write(
          JSON.stringify({
            status: 'acknowledged',
            received: payload,
          }) + '\n',
        )
      }
      break
  }
}
