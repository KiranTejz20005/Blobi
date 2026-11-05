import React, { useEffect, useRef, useState } from 'react'
import { motion, AnimatePresence } from 'motion/react'
import {
  ArrowLeft,
  ArrowUp,
  Check,
  FileCode,
  GitBranch,
  MessageSquare,
  RefreshCw,
  Terminal,
  X,
  AlertCircle,
  ChevronRight,
} from 'lucide-react'
import { ClaudeGlyph } from '../ui/ClaudeGlyph'
import type { AgentMessage, AgentSession } from '../../hooks/useAgents'
import type { FileDiff } from '../../../shared/types/diff'
import { MarkdownText } from '../ui/MarkdownText'
import { DiffCardView } from './DiffCardView'

const appleSpring = { type: 'spring' as const, stiffness: 420, damping: 30 }
const fluidSpring = { type: 'spring' as const, stiffness: 360, damping: 26 }

const SOURCE_COLOR: Record<AgentSession['source'], string> = {
  claude: '#FF9500',
  antigravity: '#0A84FF',
  codex: '#30D5A0',
  cursor: '#BF5AF2',
}

const SOURCE_NAME: Record<AgentSession['source'], string> = {
  claude: 'Claude Code',
  antigravity: 'Antigravity',
  codex: 'Codex',
  cursor: 'Cursor',
}

const formatTime = (ts: number) => {
  if (!ts) return ''
  const d = new Date(ts)
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
}

export const AGENT_CHAT_WIDTH = 620
export const AGENT_CHAT_HEIGHT = 460

interface AgentChatViewProps {
  session: AgentSession | null
  sessions?: AgentSession[]
  initialTab?: 'chat' | 'diff'
  onSelectSession?: (session: AgentSession) => void
  onBack: () => void
  onDecide?: (requestId: string, allow: boolean, answers?: Record<string, string>) => void
  onOpenFile?: (path: string, line?: number) => void
}

export const AgentChatView: React.FC<AgentChatViewProps> = ({
  session,
  sessions = [],
  initialTab = 'chat',
  onSelectSession,
  onBack,
  onDecide,
  onOpenFile,
}) => {
  const [activeTab, setActiveTab] = useState<'chat' | 'diff'>(initialTab)
  const [messages, setMessages] = useState<AgentMessage[]>([])
  const [diffs, setDiffs] = useState<FileDiff[]>([])
  const [selectedDiffIndex, setSelectedDiffIndex] = useState(0)
  const [inputText, setInputText] = useState('')
  const [loading, setLoading] = useState(true)
  const [sending, setSending] = useState(false)
  const [answering, setAnswering] = useState(false)
  const scrollRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    setActiveTab(initialTab)
  }, [initialTab])

  // Fetch live chat transcript
  const fetchTranscript = async () => {
    if (!session?.id) {
      setLoading(false)
      return
    }
    try {
      const res = await window.bridge?.invoke<AgentMessage[]>('agents:transcript', session.id)
      if (Array.isArray(res) && res.length > 0) {
        setMessages(res)
      } else {
        const initial: AgentMessage[] = []
        if (session.title) initial.push({ id: 'init-0', role: 'user', text: session.title, timestamp: session.updated })
        if (session.detail) initial.push({ id: 'init-1', role: 'assistant', text: session.detail, timestamp: session.updated })
        setMessages(initial)
      }
    } catch {
      // Ignore transcript errors
    } finally {
      setLoading(false)
    }
  }

  // Fetch live diffs
  const fetchDiffs = async () => {
    if (!session?.id) return
    try {
      const res = await window.bridge?.invoke<FileDiff[]>('agents:get-diffs', session.id)
      if (Array.isArray(res) && res.length > 0) {
        setDiffs(res)
      } else if (session.diffs?.length) {
        setDiffs(session.diffs)
      } else if (session.latestDiff) {
        setDiffs([session.latestDiff])
      }
    } catch {}
  }

  useEffect(() => {
    if (!session?.id) {
      setLoading(false)
      return
    }
    setLoading(true)
    void fetchTranscript()
    void fetchDiffs()
    const timer = setInterval(() => {
      void fetchTranscript()
      void fetchDiffs()
    }, 1500)
    return () => clearInterval(timer)
  }, [session?.id])

  useEffect(() => {
    if (scrollRef.current && activeTab === 'chat') {
      scrollRef.current.scrollTo({ top: scrollRef.current.scrollHeight, behavior: 'smooth' })
    }
  }, [messages.length, activeTab])

  const pending = session?.pending
  const questions = pending?.questions
  const [step, setStep] = useState(0)
  const [answers, setAnswers] = useState<Record<string, string>>({})
  const currentQuestion = questions?.[Math.min(step, (questions?.length ?? 1) - 1)]

  const handleSendMessage = async (e?: React.FormEvent) => {
    e?.preventDefault()
    const text = inputText.trim()
    if (!text || sending || !session?.id) return

    setInputText('')
    setSending(true)
    if (pending) {
      setAnswering(true)
    }

    const userMsg: AgentMessage = {
      id: `local-u-${Date.now()}`,
      role: 'user',
      text,
      timestamp: Date.now(),
    }
    setMessages((prev) => [...prev, userMsg])

    try {
      await window.bridge?.invoke('agents:send', session.id, text)
    } catch {
      // Handled silently
    } finally {
      setSending(false)
      if (pending) {
        setTimeout(() => setAnswering(false), 1000)
      }
      setTimeout(() => {
        if (scrollRef.current) {
          scrollRef.current.scrollTo({ top: scrollRef.current.scrollHeight, behavior: 'smooth' })
        }
      }, 60)
    }
  }

  const handleDecision = (allow: boolean, givenAnswers?: Record<string, string>) => {
    if (!pending || !onDecide) return
    setAnswering(true)
    onDecide(pending.id, allow, givenAnswers)
    setTimeout(() => setAnswering(false), 800)
  }

  const handleAnswerOption = (label: string) => {
    if (!currentQuestion || !questions) return
    const next = { ...answers, [currentQuestion.question]: label }
    if (step + 1 < questions.length) {
      setAnswers(next)
      setStep(step + 1)
    } else {
      handleDecision(true, next)
    }
  }

  if (!session) {
    return (
      <div className="flex h-full w-full flex-col select-none overflow-hidden text-white p-5" onClick={(e) => e.stopPropagation()}>
        <div className="flex shrink-0 items-center justify-between border-b border-white/[0.08] pb-3">
          <motion.button
            type="button"
            onClick={onBack}
            whileTap={{ scale: 0.94 }}
            className="group flex items-center gap-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.14] px-3 py-1.5 text-[12px] font-medium text-white/80 hover:text-white transition-colors cursor-pointer"
          >
            <ArrowLeft size={14} className="text-white/60 group-hover:text-white transition-colors" />
            <span>Back</span>
          </motion.button>
          <span className="text-[12px] font-medium text-white/40">Agent Sessions</span>
        </div>
        <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center px-4">
          <div className="grid h-12 w-12 place-items-center rounded-2xl bg-white/[0.06] border border-white/[0.08] text-white/50">
            <MessageSquare size={24} />
          </div>
          <div>
            <h3 className="text-[14px] font-semibold text-white/90">No Active Agent Sessions</h3>
            <p className="mt-1.5 max-w-[340px] text-[12px] leading-relaxed text-white/50">
              Start a session in Claude Code, Antigravity, Cursor, or Codex to interact and review diffs from the notch.
            </p>
          </div>
        </div>
      </div>
    )
  }

  const tint = SOURCE_COLOR[session.source] || '#FF9500'
  const isWaiting = session.state === 'waiting' || Boolean(pending)
  const isWorking = session.state === 'working'

  return (
    <div
      className="flex h-full w-full flex-col select-none overflow-hidden text-white bg-[#0e0e11]/98 backdrop-blur-3xl"
      onClick={(e) => e.stopPropagation()}
    >
      {/* Tier 1: Apple-grade Top Navigation Bar */}
      <div className="flex shrink-0 items-center justify-between border-b border-white/[0.08] px-4 py-2.5 bg-black/50 backdrop-blur-2xl relative z-20">
        {/* Left: Back button + Agent Identity */}
        <div className="flex items-center gap-2.5 min-w-0 flex-1">
          <motion.button
            type="button"
            onClick={onBack}
            whileHover={{ scale: 1.04 }}
            whileTap={{ scale: 0.92 }}
            className="flex items-center gap-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.15] px-2.5 py-1 text-[11px] font-medium text-white/90 transition-all cursor-pointer shrink-0 shadow-xs"
          >
            <ArrowLeft size={13} className="text-white/70" />
            <span>Back</span>
          </motion.button>

          <div className="h-3.5 w-px bg-white/12 shrink-0" />

          <div className="flex items-center gap-2 min-w-0 overflow-hidden">
            <span
              className="grid h-5 w-5 shrink-0 place-items-center rounded-full text-black shadow-xs ring-1 ring-white/20"
              style={{ background: tint }}
            >
              <ClaudeGlyph size={12} state={isWaiting ? 'asking' : 'working'} color="#000000" />
            </span>
            <div className="flex flex-col min-w-0 overflow-hidden">
              <span className="truncate text-[12px] font-semibold leading-tight text-white max-w-[170px]">
                {session.title || session.name}
              </span>
              <span className="flex items-center gap-1 text-[10px] text-white/50 leading-none mt-0.5 truncate">
                <span className="font-semibold" style={{ color: tint }}>
                  {SOURCE_NAME[session.source]}
                </span>
                <span>•</span>
                <span className="flex items-center gap-1">
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      isWaiting ? 'bg-[#FF9500] animate-pulse' : isWorking ? 'bg-[#34C759] animate-pulse' : 'bg-white/40'
                    }`}
                  />
                  <span>{isWaiting ? 'Needs you' : isWorking ? 'Working' : 'Done'}</span>
                </span>
              </span>
            </div>
          </div>
        </div>

        {/* Center: Apple Segmented Control */}
        <div className="flex items-center justify-center shrink-0 mx-2 z-10">
          <div className="flex items-center rounded-full bg-white/[0.08] p-0.5 border border-white/[0.1] shadow-inner">
            <button
              type="button"
              onClick={() => setActiveTab('chat')}
              className={`relative flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold transition-colors cursor-pointer ${
                activeTab === 'chat' ? 'text-white' : 'text-white/50 hover:text-white/80'
              }`}
            >
              {activeTab === 'chat' && (
                <motion.div
                  layoutId="agentTabPill"
                  className="absolute inset-0 rounded-full bg-white/20 shadow-xs border border-white/10"
                  transition={appleSpring}
                />
              )}
              <span className="relative z-10 flex items-center gap-1">
                <MessageSquare size={11} />
                <span>Chat</span>
                {messages.length > 0 && (
                  <span className="rounded-full bg-white/15 px-1.5 py-0.2 text-[9px] font-bold text-white/80">
                    {messages.length}
                  </span>
                )}
              </span>
            </button>

            <button
              type="button"
              onClick={() => setActiveTab('diff')}
              className={`relative flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold transition-colors cursor-pointer ${
                activeTab === 'diff' ? 'text-white' : 'text-white/50 hover:text-white/80'
              }`}
            >
              {activeTab === 'diff' && (
                <motion.div
                  layoutId="agentTabPill"
                  className="absolute inset-0 rounded-full bg-white/20 shadow-xs border border-white/10"
                  transition={appleSpring}
                />
              )}
              <span className="relative z-10 flex items-center gap-1">
                <FileCode size={11} className={diffs.length > 0 ? 'text-emerald-400' : undefined} />
                <span>Changes</span>
                {diffs.length > 0 && (
                  <span className="rounded-full bg-emerald-500/20 border border-emerald-500/30 px-1.5 py-0.2 text-[9px] font-bold text-emerald-400">
                    {diffs.length}
                  </span>
                )}
              </span>
            </button>
          </div>
        </div>

        {/* Right: Git Branch */}
        <div className="flex items-center justify-end gap-1.5 flex-1 min-w-[60px] shrink-0">
          {session.git?.branch && (
            <span className="flex items-center gap-1 rounded-full bg-white/[0.06] border border-white/[0.08] px-2.5 py-1 text-[10px] text-white/65 shadow-xs">
              <GitBranch size={10} className="text-[#0A84FF]" />
              <span className="truncate max-w-[90px]">{session.git.branch}</span>
            </span>
          )}
        </div>
      </div>

      {/* Tier 2: Multi-Session Strip (ONLY rendered when multiple sessions exist) */}
      {sessions.length > 1 && onSelectSession && (
        <div className="flex items-center gap-1.5 px-4 py-1.5 border-b border-white/[0.06] bg-black/30 overflow-x-auto [scrollbar-width:none]">
          <span className="text-[10px] font-semibold uppercase tracking-wider text-white/35 mr-1 shrink-0">
            Sessions:
          </span>
          {sessions.map((s) => (
            <button
              key={s.id}
              type="button"
              onClick={() => onSelectSession(s)}
              className={`rounded-full px-2.5 py-0.5 text-[10.5px] font-medium transition-all cursor-pointer shrink-0 ${
                s.id === session.id
                  ? 'bg-white text-black font-semibold shadow-xs'
                  : 'bg-white/[0.06] text-white/60 hover:bg-white/[0.12] hover:text-white'
              }`}
            >
              {s.name}
            </button>
          ))}
        </div>
      )}

      {/* Main Content Area: Chat or Diff */}
      <AnimatePresence mode="wait" initial={false}>
        {activeTab === 'chat' ? (
          <motion.div
            key="tab-chat"
            initial={{ opacity: 0, x: -8 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -8 }}
            transition={appleSpring}
            className="flex-1 flex flex-col min-h-0 overflow-hidden"
          >
            {/* Messages Feed */}
            <div
              ref={scrollRef}
              className="flex-1 overflow-y-auto px-4 py-3 space-y-2.5 scroll-smooth overscroll-contain select-text [scrollbar-width:thin] [scrollbar-color:rgba(255,255,255,0.15)_transparent]"
            >
              {loading && messages.length === 0 ? (
                <div className="flex h-full items-center justify-center gap-2 text-white/40 text-[12px]">
                  <motion.div animate={{ rotate: 360 }} transition={{ duration: 1, repeat: Infinity, ease: 'linear' }}>
                    <RefreshCw size={14} />
                  </motion.div>
                  <span>Connecting to agent session...</span>
                </div>
              ) : messages.length === 0 ? (
                <div className="flex h-full flex-col items-center justify-center gap-2 text-white/40">
                  <MessageSquare size={24} strokeWidth={1.5} />
                  <p className="text-[12px]">No messages in this session yet.</p>
                </div>
              ) : (
                messages.map((msg, i) => {
                  if (msg.role === 'user') {
                    return (
                      <motion.div
                        key={msg.id || i}
                        initial={{ opacity: 0, y: 6, scale: 0.98 }}
                        animate={{ opacity: 1, y: 0, scale: 1 }}
                        transition={appleSpring}
                        className="flex flex-col items-end"
                      >
                        <div className="max-w-[85%] rounded-[18px] rounded-br-[4px] bg-gradient-to-tr from-[#007AFF] to-[#0A84FF] px-3.5 py-2 text-[12.5px] font-normal leading-relaxed text-white shadow-sm">
                          {msg.text}
                        </div>
                        {msg.timestamp > 0 && (
                          <span className="mt-0.5 text-[9px] text-white/35 mr-1 font-mono">
                            {formatTime(msg.timestamp)}
                          </span>
                        )}
                      </motion.div>
                    )
                  }

                  if (msg.role === 'tool') {
                    let displayText = msg.text
                    let parsedQuestion: { question: string; header?: string; options?: { label: string; description?: string }[] } | null = null

                    // Parse question payload and interactive options
                    if (displayText.includes('{"questions":')) {
                      try {
                        const m = /\{"questions":\s*\[[\s\S]*\]\}/.exec(displayText)
                        if (m) {
                          const parsed = JSON.parse(m[0])
                          const q0 = parsed.questions?.[0]
                          if (q0 && q0.question) {
                            parsedQuestion = q0
                            displayText = `Question: ${q0.question}`
                          }
                        }
                      } catch {}
                    }

                    // Render Apple Question Card if question with options
                    if (parsedQuestion) {
                      return (
                        <motion.div
                          key={msg.id || i}
                          initial={{ opacity: 0, y: 6, scale: 0.99 }}
                          animate={{ opacity: 1, y: 0, scale: 1 }}
                          transition={appleSpring}
                          className="flex flex-col items-start w-full max-w-[94%] rounded-[16px] border border-[#FF9500]/35 bg-gradient-to-b from-[#FF9500]/15 to-[#FF9500]/05 p-3 shadow-md backdrop-blur-md"
                        >
                          <div className="flex items-center justify-between w-full">
                            <div className="flex items-center gap-1.5 text-[11px] font-semibold text-[#FF9500]">
                              <AlertCircle size={14} className="shrink-0" />
                              <span>{parsedQuestion.header || 'Question from Agent'}</span>
                            </div>
                            <span className="rounded-full bg-[#FF9500]/20 px-2 py-0.5 text-[9.5px] font-bold text-[#FF9500]">
                              Tap to answer
                            </span>
                          </div>
                          <p className="mt-1.5 text-[12.5px] font-medium text-white leading-snug">
                            {parsedQuestion.question}
                          </p>
                          {parsedQuestion.options && parsedQuestion.options.length > 0 && (
                            <div className="mt-2.5 flex flex-wrap gap-1.5">
                              {parsedQuestion.options.slice(0, 6).map((opt) => (
                                <motion.button
                                  key={opt.label}
                                  type="button"
                                  whileHover={{ scale: 1.03 }}
                                  whileTap={{ scale: 0.94 }}
                                  onClick={() => {
                                    if (pending && onDecide) {
                                      onDecide(pending.id, true, { [parsedQuestion!.question]: opt.label })
                                    } else {
                                      void window.bridge?.invoke('agents:send', session.id, opt.label)
                                    }
                                  }}
                                  className="rounded-[9px] bg-white/[0.14] hover:bg-white/[0.24] active:bg-white/[0.3] px-2.5 py-1 text-[11px] font-medium text-white transition-all cursor-pointer shadow-xs text-left"
                                >
                                  <span className="font-semibold">{opt.label}</span>
                                  {opt.description && (
                                    <span className="ml-1 text-white/50 text-[10px]">· {opt.description}</span>
                                  )}
                                </motion.button>
                              ))}
                            </div>
                          )}
                        </motion.div>
                      )
                    }

                    // Filter out trivial noisy directory checks (cd, ls, pwd)
                    const lowerText = displayText.toLowerCase()
                    const isMinorShell =
                      lowerText.startsWith('bash: cd ') ||
                      lowerText.startsWith('bash: ls ') ||
                      lowerText.startsWith('bash: pwd')
                    if (isMinorShell) {
                      return (
                        <div key={msg.id || i} className="flex items-center gap-1.5 text-[10px] text-white/35 font-mono px-1">
                          <Terminal size={10} className="text-white/25" />
                          <span className="truncate">{displayText}</span>
                        </div>
                      )
                    }

                    // Check if tool edited a file present in diffs
                    const isFileEdit =
                      lowerText.startsWith('edited ') ||
                      lowerText.startsWith('edit ') ||
                      lowerText.startsWith('write ') ||
                      lowerText.startsWith('created ')
                    const matchingDiffIndex = isFileEdit
                      ? diffs.findIndex((d) => lowerText.includes(d.fileName.toLowerCase()))
                      : -1
                    const matchingDiff = matchingDiffIndex >= 0 ? diffs[matchingDiffIndex] : null

                    // If it's a file edit with a matching diff, render only ONE clean Apple Diff card
                    if (matchingDiff) {
                      // Avoid duplicate consecutive diff cards for the same file
                      const prevMsg = i > 0 ? messages[i - 1] : null
                      if (
                        prevMsg &&
                        prevMsg.role === 'tool' &&
                        prevMsg.text.toLowerCase().includes(matchingDiff.fileName.toLowerCase())
                      ) {
                        return null
                      }

                      return (
                        <motion.div
                          key={msg.id || i}
                          initial={{ opacity: 0, y: 6, scale: 0.99 }}
                          animate={{ opacity: 1, y: 0, scale: 1 }}
                          transition={appleSpring}
                          className="flex items-center justify-between gap-3 w-full rounded-[14px] bg-white/[0.05] hover:bg-white/[0.08] border border-white/[0.1] px-3.5 py-2 transition-all shadow-xs"
                        >
                          <div className="flex items-center gap-2.5 min-w-0">
                            <div className="grid h-7 w-7 place-items-center rounded-xl bg-emerald-500/15 border border-emerald-500/25 text-emerald-400 shrink-0">
                              <FileCode size={14} />
                            </div>
                            <div className="flex flex-col min-w-0">
                              <span className="text-[12.5px] font-semibold text-white truncate">
                                {matchingDiff.fileName}
                              </span>
                              <span className="text-[10px] text-white/50 font-mono">
                                <span className="text-emerald-400 font-semibold">+{matchingDiff.added}</span>{' '}
                                <span className="text-rose-400 font-semibold">−{matchingDiff.removed}</span> lines
                              </span>
                            </div>
                          </div>
                          <motion.button
                            type="button"
                            whileHover={{ scale: 1.04 }}
                            whileTap={{ scale: 0.94 }}
                            onClick={() => {
                              setSelectedDiffIndex(matchingDiffIndex)
                              setActiveTab('diff')
                            }}
                            className="flex items-center gap-1 rounded-full bg-white/10 hover:bg-white/20 active:bg-white/25 px-2.5 py-1 text-[11px] font-semibold text-white transition-all shadow-xs cursor-pointer"
                          >
                            <span>Review Diff</span>
                            <ChevronRight size={12} />
                          </motion.button>
                        </motion.div>
                      )
                    }

                    return (
                      <motion.div
                        key={msg.id || i}
                        initial={{ opacity: 0, y: 6, scale: 0.99 }}
                        animate={{ opacity: 1, y: 0, scale: 1 }}
                        transition={appleSpring}
                        className="flex flex-col items-start w-full max-w-[92%]"
                      >
                        <div className="flex items-center gap-2 w-full rounded-[12px] border border-white/[0.08] bg-black/40 px-3 py-1.5 text-[11px] font-mono text-white/70">
                          <Terminal size={11} className="shrink-0 text-white/40" />
                          <span className="truncate flex-1">{displayText}</span>
                        </div>
                      </motion.div>
                    )
                  }

                  // Assistant message
                  return (
                    <motion.div
                      key={msg.id || i}
                      initial={{ opacity: 0, y: 6, scale: 0.98 }}
                      animate={{ opacity: 1, y: 0, scale: 1 }}
                      transition={appleSpring}
                      className="flex flex-col items-start"
                    >
                      <div className="max-w-[88%] rounded-[18px] rounded-bl-[4px] border border-white/[0.08] bg-white/[0.06] backdrop-blur-md px-3.5 py-2.5 text-[12.5px] leading-relaxed text-white/90 shadow-sm break-words">
                        <MarkdownText content={msg.text} />
                      </div>
                      {msg.timestamp > 0 && (
                        <span className="mt-0.5 text-[9px] text-white/35 ml-1 font-mono">
                          {formatTime(msg.timestamp)}
                        </span>
                      )}
                    </motion.div>
                  )
                })
              )}
            </div>

            {/* Pending Decision / Question Banner */}
            <AnimatePresence>
              {pending && !answering && (
                <motion.div
                  initial={{ opacity: 0, y: 12 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: 12 }}
                  transition={fluidSpring}
                  className="shrink-0 border-t border-white/[0.1] bg-[#141418]/95 p-3 backdrop-blur-xl"
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 min-w-0">
                      <AlertCircle size={14} className="shrink-0 text-[#FF9500]" />
                      <span className="truncate text-[12px] font-semibold text-white">
                        {currentQuestion ? currentQuestion.question : `Wants to execute: ${pending.tool}`}
                      </span>
                    </div>
                    <span className="shrink-0 rounded-full bg-[#FF9500]/20 px-2 py-0.5 text-[10px] font-bold text-[#FF9500]">
                      Action Required
                    </span>
                  </div>

                  {currentQuestion ? (
                    <div className="mt-2.5 flex flex-wrap gap-1.5">
                      {currentQuestion.options.slice(0, 6).map((opt) => (
                        <motion.button
                          key={opt.label}
                          type="button"
                          onClick={() => handleAnswerOption(opt.label)}
                          whileTap={{ scale: 0.95 }}
                          className="rounded-[9px] bg-white/[0.12] hover:bg-white/[0.22] px-3 py-1.5 text-[11.5px] font-semibold text-white transition-colors cursor-pointer"
                        >
                          {opt.label}
                        </motion.button>
                      ))}
                    </div>
                  ) : (
                    <div className="mt-2 flex items-center justify-between gap-2">
                      <p className="truncate font-mono text-[11px] text-white/60 flex-1 bg-black/30 px-2 py-1 rounded-[6px]">
                        {pending.summary}
                      </p>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <motion.button
                          type="button"
                          onClick={() => handleDecision(true)}
                          whileTap={{ scale: 0.94 }}
                          className="flex items-center gap-1 rounded-full bg-white px-3 py-1 text-[11.5px] font-semibold text-black transition-colors hover:bg-white/90 cursor-pointer"
                        >
                          <Check size={12} strokeWidth={3} />
                          <span>Allow</span>
                        </motion.button>
                        <motion.button
                          type="button"
                          onClick={() => handleDecision(false)}
                          whileTap={{ scale: 0.94 }}
                          className="flex items-center gap-1 rounded-full bg-white/[0.1] hover:bg-white/[0.18] px-3 py-1 text-[11.5px] font-semibold text-white transition-colors cursor-pointer"
                        >
                          <X size={12} strokeWidth={2.5} />
                          <span>Deny</span>
                        </motion.button>
                      </div>
                    </div>
                  )}
                </motion.div>
              )}
            </AnimatePresence>

            {/* Bottom Message Input Bar */}
            <form
              onSubmit={handleSendMessage}
              className="shrink-0 flex items-center gap-2 border-t border-white/[0.08] bg-black/50 px-3.5 py-2.5 backdrop-blur-md"
            >
              <div className="flex flex-1 items-center rounded-full border border-white/[0.12] bg-white/[0.06] px-3 py-1.5 focus-within:border-[#0A84FF] focus-within:ring-2 focus-within:ring-[#0A84FF]/25 transition-all">
                <input
                  type="text"
                  value={inputText}
                  onChange={(e) => setInputText(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' && !e.shiftKey) {
                      e.preventDefault()
                      void handleSendMessage()
                    }
                  }}
                  placeholder={`Message ${SOURCE_NAME[session.source]}...`}
                  className="w-full bg-transparent text-[12px] text-white placeholder-white/40 focus:outline-none"
                />
              </div>
              <motion.button
                type="submit"
                disabled={!inputText.trim() || sending}
                whileTap={{ scale: 0.92 }}
                className={`grid h-[30px] w-[30px] shrink-0 place-items-center rounded-full transition-all ${
                  inputText.trim() && !sending
                    ? 'bg-[#0A84FF] text-white shadow-sm hover:bg-[#0077ED] cursor-pointer'
                    : 'bg-white/[0.08] text-white/30 cursor-not-allowed'
                }`}
                aria-label="Send message"
              >
                <ArrowUp size={15} strokeWidth={2.6} />
              </motion.button>
            </form>
          </motion.div>
        ) : (
          <motion.div
            key="tab-diff"
            initial={{ opacity: 0, x: 8 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: 8 }}
            transition={appleSpring}
            className="flex-1 flex flex-col min-h-0 overflow-hidden"
          >
            {diffs.length === 0 ? (
              <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center px-4 py-8">
                <div className="grid h-12 w-12 place-items-center rounded-2xl bg-white/[0.05] border border-white/[0.08] text-white/40">
                  <FileCode size={24} strokeWidth={1.6} />
                </div>
                <div>
                  <h4 className="text-[14px] font-semibold text-white/90">No Code Changes Yet</h4>
                  <p className="mt-1 text-[12px] text-white/50 max-w-[300px]">
                    Files modified by {SOURCE_NAME[session.source]} will automatically show up here with syntax-highlighted diffs.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setActiveTab('chat')}
                  className="mt-2 flex items-center gap-1.5 rounded-full bg-white/[0.1] hover:bg-white/[0.18] px-3.5 py-1.5 text-[11.5px] font-semibold text-white transition-colors cursor-pointer"
                >
                  <MessageSquare size={12} />
                  <span>Return to Chat</span>
                </button>
              </div>
            ) : (
              <div className="flex-1 flex flex-col min-h-0 overflow-hidden">
                <DiffCardView
                  diffs={diffs}
                  initialIndex={selectedDiffIndex}
                  onBack={() => setActiveTab('chat')}
                  onOpenFile={(path, line) => {
                    if (onOpenFile) onOpenFile(path, line)
                    else void window.bridge?.invoke('agents:open-diff-file', path, line)
                  }}
                />
              </div>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
