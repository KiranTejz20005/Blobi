import { describe, it } from 'node:test'
import assert from 'node:assert'
import { PIPE_PATH, handlePipeMessage, configurePipeHandlers } from '../shared/pipe.ts'

describe('Universal Named Pipe Hook Relay Suite', () => {
  it('1. verifies pipe path configuration for platform', () => {
    if (process.platform === 'win32') {
      assert.strictEqual(PIPE_PATH, '\\\\.\\pipe\\notchforyou')
    } else {
      assert.strictEqual(PIPE_PATH, '/tmp/notchforyou.sock')
    }
  })

  it('2. handles ping command and writes formatted reply', () => {
    let written = ''
    const mockSocket = {
      write: (data: string) => {
        written += data
      },
    }
    const mockResponder = { reply: () => {} }

    handlePipeMessage({ action: 'ping' }, mockSocket, mockResponder)
    const reply = JSON.parse(written.trim())

    assert.strictEqual(reply.status, 'ok')
    assert.strictEqual(reply.service, 'notchforyou-pipe')
    assert.strictEqual(reply.version, '1.0.6')
  })

  it('3. routes approval decision to resolvePendingAgent handler', () => {
    let capturedSession = ''
    let capturedDecision = ''

    configurePipeHandlers({
      resolvePendingAgent: (sessionId, decision) => {
        capturedSession = sessionId
        capturedDecision = decision
        return true
      },
    })

    let written = ''
    const mockSocket = {
      write: (data: string) => {
        written += data
      },
    }
    const mockResponder = { reply: () => {} }

    handlePipeMessage(
      { action: 'approve', session_id: 'agent-42', decision: 'allow' },
      mockSocket,
      mockResponder,
    )

    assert.strictEqual(capturedSession, 'agent-42')
    assert.strictEqual(capturedDecision, 'allow')

    const response = JSON.parse(written.trim())
    assert.strictEqual(response.success, true)
  })

  it('4. routes agent hook events to applyAgentEvent handler', () => {
    let eventReceived: Record<string, any> | null = null

    configurePipeHandlers({
      applyAgentEvent: (event, responder) => {
        eventReceived = event
        responder.reply({ status: 'ok' })
      },
    })

    let repliedBody: any = null
    const mockSocket = { write: () => {} }
    const mockResponder = {
      reply: (body: any) => {
        repliedBody = body
      },
    }

    handlePipeMessage(
      { hook_event_name: 'PreToolUse', session_id: 's-99', tool_name: 'Edit' },
      mockSocket,
      mockResponder,
    )

    assert.ok(eventReceived)
    assert.strictEqual((eventReceived as any).tool_name, 'Edit')
    assert.strictEqual(repliedBody?.status, 'ok')
  })
})
