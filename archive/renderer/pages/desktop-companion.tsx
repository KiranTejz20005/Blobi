import React, { useEffect, useState, useRef, useMemo } from 'react'
import Head from 'next/head'
import { motion, AnimatePresence } from 'motion/react'
import { Companion, type CompanionType, companionColor } from '../components/ui/Companion'
import { PAL_TYPES, PAL_NAME, type PalType } from '../lib/pals'
import { useAgents } from '../hooks/useAgents'
import {
  AlertCircle,
  Home,
  X,
  CheckCircle2,
  Circle,
  Plus,
  Trash2,
  MessageSquare,
  Pin,
  ListTodo,
  Smile,
  Minimize2,
  Maximize2,
  Sparkles,
} from 'lucide-react'
import type { DesktopCompanionItem } from '../../main/services/companionStore'

export default function DesktopCompanionPage() {
  const [companionId, setCompanionId] = useState<string>('primary')
  const [companion, setCompanion] = useState<DesktopCompanionItem | null>(null)
  const [mode, setMode] = useState<'compact' | 'expanded'>('compact')
  const [activeTab, setActiveTab] = useState<'tasks' | 'comments' | 'avatar'>('tasks')
  const [alert, setAlert] = useState<string | null>(null)
  const [isFlyingHome, setIsFlyingHome] = useState(false)
  const [newTaskTitle, setNewTaskTitle] = useState('')
  const [newCommentText, setNewCommentText] = useState('')
  const [taskFilter, setTaskFilter] = useState<'all' | 'active' | 'done'>('all')
  const [justCompletedId, setJustCompletedId] = useState<string | null>(null)
  const [editingName, setEditingName] = useState(false)
  const [customName, setCustomName] = useState('')

  const { sessions } = useAgents()
  const compactContainerRef = useRef<HTMLDivElement>(null)
  const expandedContainerRef = useRef<HTMLDivElement>(null)

  // 1. Identify companion ID from URL query
  useEffect(() => {
    if (typeof window !== 'undefined') {
      const params = new URLSearchParams(window.location.search)
      const id = params.get('id') || 'primary'
      setCompanionId(id)
    }
  }, [])

  // 2. Load companion data from main process
  const fetchCompanion = async (id: string) => {
    if (!window.bridge) return
    const res = await window.bridge.invoke<DesktopCompanionItem | null>('companion:get', id)
    if (res) {
      setCompanion(res)
      setCustomName(res.name)
    }
  }

  useEffect(() => {
    if (!companionId) return
    void fetchCompanion(companionId)

    // Listen to real-time updates for this companion
    const unsub = window.bridge?.on<DesktopCompanionItem>(`companion:updated:${companionId}`, (updated) => {
      if (updated) {
        setCompanion(updated)
        setCustomName(updated.name)
      }
    })

    return () => {
      if (unsub) unsub()
    }
  }, [companionId])

  // 3. Agent alert check
  useEffect(() => {
    const waitingAgent = sessions.find((s) => s.state === 'waiting' && s.pending)
    if (waitingAgent) {
      setAlert(waitingAgent.pending?.summary || 'Agent needs your approval')
    } else {
      setAlert(null)
    }
  }, [sessions])

  // 4. Mouse Pass-Through hit-testing
  useEffect(() => {
    const handleMouseMove = (e: MouseEvent) => {
      if (mode === 'expanded') {
        // In expanded mode, mouse is always captured over the sheet
        window.bridge?.send('companion:set-ignore-mouse-events', false)
        return
      }

      if (!compactContainerRef.current) return
      const rect = compactContainerRef.current.getBoundingClientRect()
      const isOver =
        e.clientX >= rect.left &&
        e.clientX <= rect.right &&
        e.clientY >= rect.top &&
        e.clientY <= rect.bottom

      window.bridge?.send('companion:set-ignore-mouse-events', !isOver)
    }

    window.addEventListener('mousemove', handleMouseMove)
    return () => window.removeEventListener('mousemove', handleMouseMove)
  }, [mode])

  // Resize window when switching modes
  const handleSetMode = (nextMode: 'compact' | 'expanded') => {
    setMode(nextMode)
    void window.bridge?.invoke('companion:resize', companionId, nextMode)
    // Clear ignore mouse events when expanding
    if (nextMode === 'expanded') {
      window.bridge?.send('companion:set-ignore-mouse-events', false)
    }
  }

  const handleFlyHome = () => {
    setIsFlyingHome(true)
    setTimeout(() => {
      void window.bridge?.invoke('companion:fly-home', companionId)
    }, 380)
  }

  // Task Actions
  const handleAddTask = async (e?: React.FormEvent) => {
    if (e) e.preventDefault()
    if (!newTaskTitle.trim() || !companionId) return
    await window.bridge?.invoke('companion:add-task', companionId, newTaskTitle.trim())
    setNewTaskTitle('')
    void fetchCompanion(companionId)
  }

  const handleToggleTask = async (taskId: string) => {
    if (!companionId) return
    const current = companion?.tasks.find((t) => t.id === taskId)
    if (!current?.done) {
      setJustCompletedId(taskId)
      setTimeout(() => setJustCompletedId(null), 1200)
    }
    await window.bridge?.invoke('companion:toggle-task', companionId, taskId)
    void fetchCompanion(companionId)
  }

  const handleDeleteTask = async (taskId: string) => {
    if (!companionId) return
    await window.bridge?.invoke('companion:delete-task', companionId, taskId)
    void fetchCompanion(companionId)
  }

  // Comment Actions
  const handleAddComment = async (e?: React.FormEvent) => {
    if (e) e.preventDefault()
    if (!newCommentText.trim() || !companionId) return
    await window.bridge?.invoke('companion:add-comment', companionId, newCommentText.trim(), true)
    setNewCommentText('')
    void fetchCompanion(companionId)
  }

  const handleDeleteComment = async (commentId: string) => {
    if (!companionId) return
    await window.bridge?.invoke('companion:delete-comment', companionId, commentId)
    void fetchCompanion(companionId)
  }

  const handlePinComment = async (commentId: string) => {
    if (!companionId) return
    const isCurrentlyPinned = companion?.comments.find((c) => c.id === commentId)?.pinned
    await window.bridge?.invoke('companion:pin-comment', companionId, isCurrentlyPinned ? null : commentId)
    void fetchCompanion(companionId)
  }

  // Avatar / Name Actions
  const handleChangeAvatar = async (pal: PalType) => {
    if (!companionId) return
    await window.bridge?.invoke('companion:update-avatar', companionId, pal)
    void fetchCompanion(companionId)
  }

  const handleSaveName = async () => {
    if (!companionId || !customName.trim()) return
    await window.bridge?.invoke('companion:update-avatar', companionId, companion?.avatar || 'mochi', customName.trim())
    setEditingName(false)
    void fetchCompanion(companionId)
  }

  const handleSpawnAnother = async () => {
    const palTypes: PalType[] = ['bun', 'pip', 'toasty', 'jelly', 'cloudy', 'boba', 'pengu', 'waffle']
    const randomPal = palTypes[Math.floor(Math.random() * palTypes.length)]
    await window.bridge?.invoke('companion:spawn', {
      avatar: randomPal,
      name: PAL_NAME[randomPal],
      x: (companion?.x || 200) + 120,
      y: (companion?.y || 200) + 40,
    })
  }

  const avatar = (companion?.avatar as CompanionType) || 'mochi'
  const tasks = companion?.tasks || []
  const comments = companion?.comments || []
  const completedCount = tasks.filter((t) => t.done).length
  const totalCount = tasks.length
  const pinnedComment = comments.find((c) => c.pinned)?.text || companion?.activeBubble

  const filteredTasks = useMemo(() => {
    if (taskFilter === 'active') return tasks.filter((t) => !t.done)
    if (taskFilter === 'done') return tasks.filter((t) => t.done)
    return tasks
  }, [tasks, taskFilter])

  return (
    <>
      <Head>
        <title>{companion?.name || 'Blobi Companion'}</title>
      </Head>

      <div className="w-screen h-screen overflow-hidden flex items-center justify-center bg-transparent select-none">
        {mode === 'compact' ? (
          /* ================= COMPACT FLOATING VIEW ================= */
          <motion.div
            ref={compactContainerRef}
            initial={{ scale: 0.8, opacity: 0 }}
            animate={
              isFlyingHome
                ? { scale: 0.1, opacity: 0, y: -250 }
                : { scale: 1, opacity: 1, y: 0 }
            }
            transition={{ type: 'spring', stiffness: 350, damping: 25 }}
            className="relative flex flex-col items-center justify-center p-2 cursor-grab active:cursor-grabbing group"
            style={{ WebkitAppRegion: 'drag' } as React.CSSProperties}
            title={`${companion?.name || 'Blobi'} - Drag anywhere on screen. Double-click to send back.`}
            onDoubleClick={handleFlyHome}
          >
            {/* Ambient Pal Glow */}
            <div
              className="absolute inset-2 rounded-full blur-xl pointer-events-none -z-10 opacity-30"
              style={{ backgroundColor: companionColor(avatar) }}
            />

            {/* Speech Bubble (Pinned Note or Status) */}
            <AnimatePresence>
              {pinnedComment && (
                <motion.div
                  initial={{ opacity: 0, y: 6, scale: 0.9 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={{ opacity: 0, y: 4, scale: 0.9 }}
                  onClick={() => handleSetMode('expanded')}
                  className="mb-1.5 max-w-[150px] px-2.5 py-1 rounded-2xl bg-black/85 backdrop-blur-md border border-white/15 text-white shadow-xl text-center cursor-pointer pointer-events-auto hover:border-white/30 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                  style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
                  title="Click to view tasks and notes"
                >
                  <p className="text-[11px] font-medium leading-snug line-clamp-2 text-white/95">
                    {pinnedComment}
                  </p>
                  {/* Bubble pointer triangle */}
                  <div className="w-2 h-2 bg-black/85 border-r border-b border-white/15 rotate-45 mx-auto -mb-2 mt-0.5" />
                </motion.div>
              )}
            </AnimatePresence>

            {/* Alert Exclamation Orb */}
            <AnimatePresence>
              {alert && (
                <motion.div
                  initial={{ scale: 0, y: 10 }}
                  animate={{ scale: [1, 1.25, 1], y: 0 }}
                  exit={{ scale: 0 }}
                  transition={{ duration: 0.6, repeat: Infinity, repeatDelay: 1.2 }}
                  className="absolute top-2 right-2 z-30 flex items-center justify-center w-6 h-6 rounded-full bg-amber-500 text-black shadow-lg border-2 border-black"
                  title={alert}
                >
                  <AlertCircle className="w-3.5 h-3.5" />
                </motion.div>
              )}
            </AnimatePresence>

            {/* Interactive Pal Avatar */}
            <div className="relative pointer-events-auto">
              <Companion type={avatar} size={84} interactive state={alert ? 'working' : 'default'} />
            </div>

            {/* Mini Task Counter Pill */}
            <motion.div
              onClick={() => handleSetMode('expanded')}
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.95 }}
              className="mt-1 px-2.5 py-0.5 rounded-full bg-black/80 backdrop-blur-md border border-white/15 text-white/80 text-[10px] font-semibold flex items-center gap-1.5 shadow-md cursor-pointer pointer-events-auto hover:bg-white/10 hover:text-white transition-[background-color,border-color,color,opacity,transform,box-shadow]"
              style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
              title="Click to open tasks & comments"
            >
              <CheckCircle2 className="w-3 h-3 text-emerald-400" />
              <span>
                {totalCount > 0 ? `${completedCount}/${totalCount} tasks` : 'Assign task'}
              </span>
            </motion.div>

            {/* Hover Floating Controls Pill */}
            <div
              className="absolute -bottom-2.5 flex items-center gap-1 px-2 py-0.5 rounded-full bg-black/90 backdrop-blur-md border border-white/15 opacity-0 group-hover:opacity-100 transition-opacity duration-200 pointer-events-auto shadow-2xl"
              style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
            >
              <button
                type="button"
                onClick={() => handleSetMode('expanded')}
                className="p-1 rounded-full text-white/70 hover:text-white hover:bg-white/15 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                title="Open Tasks & Comments"
              >
                <Maximize2 className="w-3 h-3" />
              </button>
              <div className="w-px h-2.5 bg-white/20" />
              <button
                type="button"
                onClick={handleFlyHome}
                className="p-1 rounded-full text-white/70 hover:text-white hover:bg-white/15 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                title="Return to Notch"
              >
                <Home className="w-3 h-3" />
              </button>
              <div className="w-px h-2.5 bg-white/20" />
              <button
                type="button"
                onClick={() => void window.bridge?.invoke('companion:close', companionId)}
                className="p-1 rounded-full text-white/70 hover:text-rose-400 hover:bg-rose-500/20 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                title="Hide Companion"
              >
                <X className="w-3 h-3" />
              </button>
            </div>
          </motion.div>
        ) : (
          /* ================= EXPANDED FROSTED GLASS SHEET ================= */
          <motion.div
            ref={expandedContainerRef}
            initial={{ scale: 0.9, opacity: 0, y: 15 }}
            animate={{ scale: 1, opacity: 1, y: 0 }}
            exit={{ scale: 0.9, opacity: 0 }}
            transition={{ type: 'spring', stiffness: 380, damping: 28 }}
            className="w-[330px] h-[480px] rounded-3xl bg-neutral-900/90 backdrop-blur-2xl border border-white/15 shadow-2xl flex flex-col overflow-hidden text-white"
          >
            {/* Top Bar / Drag Grip */}
            <div
              className="px-4 py-3 flex items-center justify-between border-b border-white/10 bg-white/[0.03] cursor-grab active:cursor-grabbing select-none"
              style={{ WebkitAppRegion: 'drag' } as React.CSSProperties}
            >
              <div className="flex items-center gap-2.5">
                <div className="w-7 h-7 rounded-full bg-black/40 border border-white/10 flex items-center justify-center overflow-hidden">
                  <Companion type={avatar} size={30} state="default" />
                </div>
                {editingName ? (
                  <div
                    className="flex items-center gap-1"
                    style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
                  >
                    <input
                      type="text"
                      value={customName}
                      onChange={(e) => setCustomName(e.target.value)}
                      onKeyDown={(e) => e.key === 'Enter' && handleSaveName()}
                      onBlur={handleSaveName}
                      autoFocus
                      className="px-1.5 py-0.5 rounded bg-black/60 border border-white/20 text-xs font-semibold text-white focus:outline-none focus:border-blue-400 w-24"
                    />
                  </div>
                ) : (
                  <button
                    type="button"
                    onClick={() => setEditingName(true)}
                    className="text-xs font-bold tracking-tight hover:text-blue-400 transition-colors flex items-center gap-1"
                    title="Click to rename"
                    style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
                  >
                    <span>{companion?.name || 'Blobi'}</span>
                    <span className="text-[10px] text-white/40">✎</span>
                  </button>
                )}
                <span className="text-[10px] px-2 py-0.5 rounded-full bg-white/10 text-white/70 font-medium">
                  {completedCount}/{totalCount}
                </span>
              </div>

              {/* Action Buttons */}
              <div
                className="flex items-center gap-1.5"
                style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
              >
                <button
                  type="button"
                  onClick={handleFlyHome}
                  className="p-1 rounded-full text-white/60 hover:text-white hover:bg-white/10 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                  title="Return to Notch"
                >
                  <Home className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => handleSetMode('compact')}
                  className="p-1 rounded-full text-white/60 hover:text-white hover:bg-white/10 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                  title="Collapse to Pal"
                >
                  <Minimize2 className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => void window.bridge?.invoke('companion:close', companionId)}
                  className="p-1 rounded-full text-white/60 hover:text-rose-400 hover:bg-rose-500/20 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                  title="Close Companion"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            {/* Segmented Tab Navigation */}
            <div
              className="p-2 flex gap-1 bg-black/30 border-b border-white/5"
              style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
            >
              <button
                type="button"
                onClick={() => setActiveTab('tasks')}
                className={`flex-1 py-1.5 rounded-xl text-xs font-semibold flex items-center justify-center gap-1.5 transition-[background-color,border-color,color,opacity,transform,box-shadow] ${
                  activeTab === 'tasks'
                    ? 'bg-white/15 text-white shadow-sm'
                    : 'text-white/50 hover:text-white/80 hover:bg-white/5'
                }`}
              >
                <ListTodo className="w-3.5 h-3.5" />
                <span>Tasks</span>
                {totalCount > 0 && (
                  <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-white/10 text-white/80">
                    {totalCount}
                  </span>
                )}
              </button>

              <button
                type="button"
                onClick={() => setActiveTab('comments')}
                className={`flex-1 py-1.5 rounded-xl text-xs font-semibold flex items-center justify-center gap-1.5 transition-[background-color,border-color,color,opacity,transform,box-shadow] ${
                  activeTab === 'comments'
                    ? 'bg-white/15 text-white shadow-sm'
                    : 'text-white/50 hover:text-white/80 hover:bg-white/5'
                }`}
              >
                <MessageSquare className="w-3.5 h-3.5" />
                <span>Notes</span>
                {comments.length > 0 && (
                  <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-white/10 text-white/80">
                    {comments.length}
                  </span>
                )}
              </button>

              <button
                type="button"
                onClick={() => setActiveTab('avatar')}
                className={`flex-1 py-1.5 rounded-xl text-xs font-semibold flex items-center justify-center gap-1.5 transition-[background-color,border-color,color,opacity,transform,box-shadow] ${
                  activeTab === 'avatar'
                    ? 'bg-white/15 text-white shadow-sm'
                    : 'text-white/50 hover:text-white/80 hover:bg-white/5'
                }`}
              >
                <Smile className="w-3.5 h-3.5" />
                <span>Pal</span>
              </button>
            </div>

            {/* Tab Contents */}
            <div
              className="flex-1 overflow-y-auto p-3 text-xs [scrollbar-color:rgba(255,255,255,0.2)_transparent] [scrollbar-width:thin]"
              style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
            >
              {/* TAB 1: TASKS */}
              {activeTab === 'tasks' && (
                <div className="flex flex-col h-full">
                  {/* Quick Add Task Input */}
                  <form onSubmit={handleAddTask} className="flex gap-1.5 mb-2.5">
                    <input
                      type="text"
                      placeholder="Add a new task..."
                      value={newTaskTitle}
                      onChange={(e) => setNewTaskTitle(e.target.value)}
                      className="flex-1 px-3 py-1.5 rounded-xl bg-white/10 border border-white/15 text-xs text-white placeholder-white/40 focus:outline-none focus:border-blue-400 focus:bg-white/15 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                    />
                    <button
                      type="submit"
                      disabled={!newTaskTitle.trim()}
                      className="px-3 py-1.5 rounded-xl bg-blue-600 hover:bg-blue-500 disabled:opacity-40 disabled:hover:bg-blue-600 text-white text-xs font-semibold transition-[background-color,border-color,color,opacity,transform,box-shadow] flex items-center justify-center shadow-md"
                    >
                      <Plus className="w-3.5 h-3.5" />
                    </button>
                  </form>

                  {/* Filter Pills */}
                  {tasks.length > 0 && (
                    <div className="flex items-center justify-between pb-2 mb-2 border-b border-white/5 text-[11px] text-white/50">
                      <div className="flex gap-2">
                        <button
                          type="button"
                          onClick={() => setTaskFilter('all')}
                          className={`hover:text-white transition-colors ${taskFilter === 'all' ? 'text-blue-400 font-semibold' : ''}`}
                        >
                          All ({tasks.length})
                        </button>
                        <span>·</span>
                        <button
                          type="button"
                          onClick={() => setTaskFilter('active')}
                          className={`hover:text-white transition-colors ${taskFilter === 'active' ? 'text-blue-400 font-semibold' : ''}`}
                        >
                          Active ({tasks.length - completedCount})
                        </button>
                        <span>·</span>
                        <button
                          type="button"
                          onClick={() => setTaskFilter('done')}
                          className={`hover:text-white transition-colors ${taskFilter === 'done' ? 'text-blue-400 font-semibold' : ''}`}
                        >
                          Done ({completedCount})
                        </button>
                      </div>
                      {totalCount > 0 && (
                        <span className="text-[10px] font-medium text-emerald-400/90">
                          {Math.round((completedCount / totalCount) * 100)}%
                        </span>
                      )}
                    </div>
                  )}

                  {/* Task List */}
                  <div className="flex-1 overflow-y-auto space-y-1.5">
                    {filteredTasks.length === 0 ? (
                      <div className="h-44 flex flex-col items-center justify-center text-center text-white/40 px-4">
                        <ListTodo className="w-8 h-8 mb-2 opacity-30" />
                        <p className="text-xs font-medium">No tasks found</p>
                        <p className="text-[10px] mt-0.5 text-white/30">
                          Type above to assign this companion a task!
                        </p>
                      </div>
                    ) : (
                      filteredTasks.map((t) => (
                        <motion.div
                          key={t.id}
                          initial={{ opacity: 0, y: 3 }}
                          animate={{ opacity: 1, y: 0 }}
                          className={`group flex items-center justify-between p-2 rounded-xl transition-[background-color,border-color,color,opacity,transform,box-shadow] ${
                            t.done
                              ? 'bg-emerald-950/20 border border-emerald-500/20 text-white/60'
                              : 'bg-white/[0.04] border border-white/10 hover:bg-white/[0.08] text-white/90'
                          }`}
                        >
                          <button
                            type="button"
                            onClick={() => handleToggleTask(t.id)}
                            className="flex items-center gap-2.5 flex-1 text-left min-w-0"
                          >
                            {t.done ? (
                              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                            ) : (
                              <Circle className="w-4 h-4 text-white/40 group-hover:text-white/70 transition-colors shrink-0" />
                            )}
                            <span
                              className={`text-xs break-words line-clamp-2 ${
                                t.done ? 'line-through text-white/40' : 'text-white/90'
                              }`}
                            >
                              {t.title}
                            </span>
                            {justCompletedId === t.id && (
                              <motion.span
                                initial={{ scale: 0 }}
                                animate={{ scale: 1.2 }}
                                exit={{ scale: 0 }}
                                className="text-[10px] text-amber-300 ml-1"
                              >
                                ✨
                              </motion.span>
                            )}
                          </button>
                          <button
                            type="button"
                            onClick={() => handleDeleteTask(t.id)}
                            className="p-1 rounded-lg text-white/30 hover:text-rose-400 hover:bg-rose-500/10 opacity-0 group-hover:opacity-100 transition-[background-color,border-color,color,opacity,transform,box-shadow] shrink-0 ml-1.5"
                            title="Delete task"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </motion.div>
                      ))
                    )}
                  </div>
                </div>
              )}

              {/* TAB 2: COMMENTS / REMARKS */}
              {activeTab === 'comments' && (
                <div className="flex flex-col h-full">
                  {/* Quick Add Comment Form */}
                  <form onSubmit={handleAddComment} className="flex gap-1.5 mb-2.5">
                    <input
                      type="text"
                      placeholder="Add a comment or remark..."
                      value={newCommentText}
                      onChange={(e) => setNewCommentText(e.target.value)}
                      className="flex-1 px-3 py-1.5 rounded-xl bg-white/10 border border-white/15 text-xs text-white placeholder-white/40 focus:outline-none focus:border-blue-400 focus:bg-white/15 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                    />
                    <button
                      type="submit"
                      disabled={!newCommentText.trim()}
                      className="px-3 py-1.5 rounded-xl bg-purple-600 hover:bg-purple-500 disabled:opacity-40 disabled:hover:bg-purple-600 text-white text-xs font-semibold transition-[background-color,border-color,color,opacity,transform,box-shadow] flex items-center justify-center shadow-md"
                    >
                      <Plus className="w-3.5 h-3.5" />
                    </button>
                  </form>

                  <p className="text-[10px] text-white/40 mb-2">
                    💡 Pinned notes float as a speech bubble over your desktop pal!
                  </p>

                  {/* Comments List */}
                  <div className="flex-1 overflow-y-auto space-y-1.5">
                    {comments.length === 0 ? (
                      <div className="h-44 flex flex-col items-center justify-center text-center text-white/40 px-4">
                        <MessageSquare className="w-8 h-8 mb-2 opacity-30" />
                        <p className="text-xs font-medium">No notes yet</p>
                        <p className="text-[10px] mt-0.5 text-white/30">
                          Add a note or remark to display as a speech bubble.
                        </p>
                      </div>
                    ) : (
                      comments.map((c) => (
                        <div
                          key={c.id}
                          className={`group p-2.5 rounded-xl border transition-[background-color,border-color,color,opacity,transform,box-shadow] ${
                            c.pinned
                              ? 'bg-purple-950/25 border-purple-500/30'
                              : 'bg-white/[0.04] border-white/10 hover:bg-white/[0.08]'
                          }`}
                        >
                          <div className="flex items-start justify-between gap-2">
                            <p className="text-xs text-white/90 leading-snug flex-1 break-words">
                              {c.text}
                            </p>
                            <div className="flex items-center gap-1 shrink-0">
                              <button
                                type="button"
                                onClick={() => handlePinComment(c.id)}
                                className={`p-1 rounded-lg transition-[background-color,border-color,color,opacity,transform,box-shadow] ${
                                  c.pinned
                                    ? 'text-purple-400 bg-purple-500/20'
                                    : 'text-white/30 hover:text-purple-300 hover:bg-purple-500/10 opacity-0 group-hover:opacity-100'
                                }`}
                                title={c.pinned ? 'Unpin speech bubble' : 'Pin as active speech bubble'}
                              >
                                <Pin className="w-3.5 h-3.5" />
                              </button>
                              <button
                                type="button"
                                onClick={() => handleDeleteComment(c.id)}
                                className="p-1 rounded-lg text-white/30 hover:text-rose-400 hover:bg-rose-500/10 opacity-0 group-hover:opacity-100 transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                                title="Delete comment"
                              >
                                <Trash2 className="w-3.5 h-3.5" />
                              </button>
                            </div>
                          </div>
                          <span className="block mt-1 text-[9px] text-white/30">
                            {new Date(c.createdAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                          </span>
                        </div>
                      ))
                    )}
                  </div>
                </div>
              )}

              {/* TAB 3: PAL & MULTI-COMPANION SETTINGS */}
              {activeTab === 'avatar' && (
                <div className="flex flex-col h-full space-y-4">
                  <div>
                    <label className="block text-[11px] font-semibold text-white/70 mb-2">
                      Choose Avatar
                    </label>
                    <div className="grid grid-cols-3 gap-2">
                      {PAL_TYPES.map((type) => (
                        <button
                          key={type}
                          type="button"
                          onClick={() => handleChangeAvatar(type)}
                          className={`p-2 rounded-2xl flex flex-col items-center gap-1 border transition-[background-color,border-color,color,opacity,transform,box-shadow] ${
                            avatar === type
                              ? 'bg-blue-600/20 border-blue-500 shadow-md shadow-blue-500/10'
                              : 'bg-white/[0.04] border-white/10 hover:bg-white/[0.08]'
                          }`}
                        >
                          <Companion type={type} size={42} state="default" />
                          <span className="text-[10px] font-medium text-white/80">
                            {PAL_NAME[type]}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="pt-2 border-t border-white/10">
                    <label className="block text-[11px] font-semibold text-white/70 mb-2">
                      Multiple Companions
                    </label>
                    <button
                      type="button"
                      onClick={handleSpawnAnother}
                      className="w-full py-2 px-3 rounded-xl bg-gradient-to-r from-blue-600 to-indigo-600 hover:from-blue-500 hover:to-indigo-500 text-white text-xs font-semibold flex items-center justify-center gap-2 shadow-lg transition-[background-color,border-color,color,opacity,transform,box-shadow]"
                    >
                      <Sparkles className="w-3.5 h-3.5" />
                      <span>Spawn Another Companion on Screen</span>
                    </button>
                    <p className="mt-1 text-[10px] text-white/40 text-center">
                      Run multiple companions simultaneously for different projects!
                    </p>
                  </div>
                </div>
              )}
            </div>
          </motion.div>
        )}
      </div>
    </>
  )
}
