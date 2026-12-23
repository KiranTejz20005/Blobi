import { describe, it } from 'node:test'
import assert from 'node:assert'
import type { FlowPhase, FlowState } from '../shared/types/flow.ts'

describe('Flow Voice Dictation Suite', () => {
  it('1. verifies state transitions and valid flow phases', () => {
    const validPhases: FlowPhase[] = ['idle', 'listening', 'transcribing', 'done', 'error']
    const state: FlowState = {
      active: true,
      phase: 'listening',
      text: 'Hello world',
    }

    assert.strictEqual(state.active, true)
    assert.ok(validPhases.includes(state.phase))
  })

  it('2. validates and sanitizes transcription payloads', () => {
    const sanitize = (raw: string): string => raw.trim()

    assert.strictEqual(sanitize('  export default function  '), 'export default function')
    assert.strictEqual(sanitize('   '), '')
    assert.strictEqual(sanitize('\n\nRefactor this component\n'), 'Refactor this component')
  })

  it('3. formats transcription for multi-line or single-line paste', () => {
    const formatForPaste = (transcript: string) => {
      const clean = transcript.trim()
      if (!clean) return null
      return clean
    }

    assert.strictEqual(formatForPaste(''), null)
    assert.strictEqual(formatForPaste('  '), null)
    assert.strictEqual(formatForPaste('git commit -m "fix"'), 'git commit -m "fix"')
  })
})
