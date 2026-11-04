/**
 * Agent Hook & Answer Response Formatter for Claude Code and Antigravity.
 *
 * Implements the exact Claude Code 2.1.85+ hook specification:
 * - PreToolUse AskUserQuestion expects hookSpecificOutput with permissionDecision and updatedInput.answers
 * - PermissionRequest expects hookSpecificOutput with decision.behavior and updatedInput.answers
 */

export interface HookOutputPayload {
  hookSpecificOutput: {
    hookEventName: string
    permissionDecision?: 'allow' | 'deny'
    decision?: {
      behavior: 'allow' | 'deny'
      message?: string
      updatedInput?: Record<string, unknown>
    }
    updatedInput?: Record<string, unknown>
  }
}

export function buildAnswerReply(
  eventName: string,
  allow: boolean,
  input: Record<string, unknown> | undefined,
  answers: Record<string, string | string[]>,
  textFallback?: string,
): HookOutputPayload {
  const mergedInput = { ...(input ?? {}) }
  if (answers && Object.keys(answers).length > 0) {
    mergedInput.answers = answers
  }
  if (textFallback) {
    mergedInput.answer = textFallback
    mergedInput.prompt = textFallback
  }

  if (eventName === 'PreToolUse') {
    return allow
      ? {
          hookSpecificOutput: {
            hookEventName: 'PreToolUse',
            permissionDecision: 'allow',
            updatedInput: mergedInput,
          },
        }
      : {
          hookSpecificOutput: {
            hookEventName: 'PreToolUse',
            permissionDecision: 'deny',
          },
        }
  }

  // PermissionRequest (or fallback)
  return allow
    ? {
        hookSpecificOutput: {
          hookEventName: 'PermissionRequest',
          decision: {
            behavior: 'allow',
            updatedInput: mergedInput,
          },
        },
      }
    : {
        hookSpecificOutput: {
          hookEventName: 'PermissionRequest',
          decision: {
            behavior: 'deny',
            message: 'Denied from NotchForYou',
          },
        },
      }
}

