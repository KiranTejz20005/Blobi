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
