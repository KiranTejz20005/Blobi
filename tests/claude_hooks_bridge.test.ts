import { describe, it } from 'node:test'
import assert from 'node:assert'
import { buildAnswerReply } from '../shared/agentBridge.ts'

describe('Claude Code Hooks & Bridge Protocol Suite', () => {
  it('1. formats PreToolUse answer payload with permissionDecision and updatedInput.answers', () => {
    const input = {
      questions: [
        {
          question: 'What do you mean by auth?',
          options: [{ label: 'OAuth' }, { label: 'JWT' }],
        },
      ],
    }
    const answers = { 'What do you mean by auth?': 'OAuth' }

    const reply = buildAnswerReply('PreToolUse', true, input, answers, 'OAuth')

    assert.deepStrictEqual(reply, {
      hookSpecificOutput: {
        hookEventName: 'PreToolUse',
        permissionDecision: 'allow',
        updatedInput: {
          questions: input.questions,
          answers: { 'What do you mean by auth?': 'OAuth' },
          answer: 'OAuth',
          prompt: 'OAuth',
        },
      },
    })
  })

  it('2. formats PreToolUse denial payload with permissionDecision: deny', () => {
    const input = { tool: 'Bash', command: 'rm -rf /' }
    const reply = buildAnswerReply('PreToolUse', false, input, {})

    assert.deepStrictEqual(reply, {
      hookSpecificOutput: {
        hookEventName: 'PreToolUse',
        permissionDecision: 'deny',
      },
    })
  })

  it('3. formats PermissionRequest answer payload with decision.behavior and decision.updatedInput', () => {
    const input = {
      questions: [{ question: 'Which screen should I build?', options: [{ label: 'Mobile' }, { label: 'Desktop' }] }],
    }
    const answers = { 'Which screen should I build?': 'Mobile' }

    const reply = buildAnswerReply('PermissionRequest', true, input, answers, 'Mobile')

    assert.deepStrictEqual(reply, {
      hookSpecificOutput: {
        hookEventName: 'PermissionRequest',
        decision: {
          behavior: 'allow',
          updatedInput: {
            questions: input.questions,
            answers: { 'Which screen should I build?': 'Mobile' },
            answer: 'Mobile',
            prompt: 'Mobile',
          },
        },
      },
    })
  })

  it('4. formats PermissionRequest denial payload with behavior: deny and message', () => {
    const reply = buildAnswerReply('PermissionRequest', false, {}, {})

    assert.deepStrictEqual(reply, {
      hookSpecificOutput: {
        hookEventName: 'PermissionRequest',
        decision: {
          behavior: 'deny',
          message: 'Denied from NotchForYou',
        },
      },
    })
  })

  it('5. preserves multi-select array answers in updatedInput', () => {
    const input = {
      questions: [{ question: 'Select items', multiSelect: true }],
    }
    const answers = { 'Select items': ['Item A', 'Item B'] }
    const reply = buildAnswerReply('PreToolUse', true, input, answers)

    assert.deepStrictEqual(reply.hookSpecificOutput.updatedInput?.answers, {
      'Select items': ['Item A', 'Item B'],
    })
  })
})
