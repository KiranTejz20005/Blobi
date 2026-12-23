import React, { useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { Check } from 'lucide-react'
import { ASKING, ClaudeGlyph } from '../ui/ClaudeGlyph'
import { body, pop } from '../../lib/motion'
import type { AgentSession } from '../../hooks/useAgents'

export const AGENT_ASK_WIDTH = 448

/** The notch's height for this request: a permission has its command and two buttons; a question
 *  has its text and as many rows of answers as the longest of its questions offers. */
export const agentAskHeight = (session: AgentSession) => {
  const questions = session.pending?.questions
  if (!questions) return 140
  const rows = Math.max(...questions.map((q) => (q.multiSelect ? 1 : Math.ceil(Math.min(q.options.length, 4) / 2))))
  return 96 + rows * 34
}

const stopClick = (event: React.SyntheticEvent) => event.stopPropagation()

/**
 * An agent needs an answer: the notch opens on this alone, whatever it was showing. A question
 * lists the answers Claude offers as buttons (several questions go one at a time); a permission
 * shows what it wants to run, with Allow and Deny. Either way, one press and it is sent, and the
 * notch folds away. Later leaves it unanswered, with the circle still asking.
 */
export const AgentAskView: React.FC<{
  session: AgentSession
  /** How many other sessions are also waiting. */
  others: number
  onDecide: (requestId: string, allow: boolean, answers?: Record<string, string>) => void
  onLater: () => void
}> = ({ session, others, onDecide, onLater }) => {
  const request = session.pending
  const [step, setStep] = useState(0)
  const [answers, setAnswers] = useState<Record<string, string>>({})
  const [sent, setSent] = useState(false)
  if (!request) return null

  const questions = request.questions
  const question = questions?.[Math.min(step, (questions?.length ?? 1) - 1)]

  const send = (allow: boolean, given?: Record<string, string>) => {
    setSent(true)
    onDecide(request.id, allow, given)
  }
  const choose = (label: string) => {
    if (!question || !questions) return
    const next = { ...answers, [question.question]: label }
    if (step + 1 < questions.length) {
      setAnswers(next)
      setStep(step + 1)
    } else send(true, next)
  }

  return (
    <div className="flex h-full gap-3.5" onClick={stopClick}>
      <motion.div
        className="mt-0.5 grid h-[40px] w-[40px] shrink-0 place-items-center rounded-full bg-white/[0.07]"
        initial={{ scale: 0.4, opacity: 0, rotate: -40 }}
        animate={{ scale: 1, opacity: 1, rotate: 0 }}
        transition={pop}
      >
        <ClaudeGlyph size={24} state="asking" />
      </motion.div>

      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex items-center gap-1.5 text-[11px] leading-none">
          <span className="truncate font-semibold" style={{ color: ASKING }}>
            {session.name}
          </span>
          <span className="shrink-0 text-white/45">· {question ? question.header || 'Question' : request.tool}</span>
          {others > 0 && <span className="shrink-0 text-white/45">· +{others} more</span>}
          <button type="button" onClick={onLater} className="ml-auto shrink-0 rounded-full px-1.5 py-1 font-medium text-white/45 transition-colors hover:text-white">
            Later
          </button>
        </div>

        <AnimatePresence mode="wait" initial={false}>
          {sent ? (
            <motion.div key="sent" className="flex flex-1 items-center gap-2" initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} transition={body}>
              <span className="grid h-[22px] w-[22px] place-items-center rounded-full bg-[#34C759]">
                <Check size={13} strokeWidth={3.4} className="text-black" />
              </span>
              <span className="text-[14px] font-semibold text-white">Sent to Claude</span>
            </motion.div>
          ) : question ? (
            <motion.div
              key={`q${step}`}
              className="flex min-h-0 flex-1 flex-col"
              initial={{ opacity: 0, x: 14 }}
              animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, x: -14, transition: { duration: 0.12 } }}
              transition={body}
            >
              <p className="mt-1.5 line-clamp-3 break-words text-[15px] font-semibold leading-snug tracking-[-0.01em] text-white">{question.question}</p>
              {question.multiSelect || question.options.length === 0 ? (
                <p className="mt-2 text-[12px] leading-snug text-white/55">{question.multiSelect ? 'Pick several in the terminal.' : 'Answer in the terminal.'}</p>
              ) : (
                <div className="mt-auto grid grid-cols-2 gap-1.5 pt-2">
                  {question.options.slice(0, 4).map((option, i) => (
                    <motion.button
                      key={option.label}
                      type="button"
                      title={option.description || undefined}
                      onClick={() => choose(option.label)}
                      initial={{ opacity: 0, y: 8, scale: 0.95 }}
                      animate={{ opacity: 1, y: 0, scale: 1 }}
                      whileTap={{ scale: 0.96 }}
                      transition={{ ...body, delay: 0.06 + i * 0.04 }}
                      className="h-[28px] truncate rounded-[10px] bg-white/[0.1] px-3 text-left text-[12.5px] font-semibold text-white transition-colors hover:bg-white/[0.18]"
                    >
                      {option.label}
                    </motion.button>
                  ))}
                </div>
              )}
            </motion.div>
          ) : (
            <motion.div key="permission" className="flex min-h-0 flex-1 flex-col" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={body}>
              <p className="mt-1.5 text-[14px] font-semibold leading-tight text-white">Wants to use {request.tool}</p>
              <p className="mt-1.5 line-clamp-3 break-all rounded-[10px] bg-white/[0.06] px-2.5 py-1.5 font-mono text-[11px] leading-snug text-white/70">{request.summary}</p>
              <div className="mt-auto flex gap-1.5 pt-2">
                <motion.button
                  type="button"
                  whileTap={{ scale: 0.95 }}
                  transition={body}
                  onClick={() => send(true)}
                  className="h-[28px] rounded-full bg-white px-4 text-[12.5px] font-semibold text-black transition-colors hover:bg-white/90"
                >
                  Allow
                </motion.button>
                <motion.button
                  type="button"
                  whileTap={{ scale: 0.95 }}
                  transition={body}
                  onClick={() => send(false)}
                  className="h-[28px] rounded-full bg-white/[0.1] px-4 text-[12.5px] font-semibold text-white transition-colors hover:bg-white/[0.18]"
                >
                  Deny
                </motion.button>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  )
}
