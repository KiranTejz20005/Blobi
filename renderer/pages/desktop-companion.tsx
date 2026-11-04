import React, { useEffect, useState, useRef } from 'react'
import Head from 'next/head'
import { motion, AnimatePresence } from 'framer-motion'
import { Companion, type CompanionType } from '../components/ui/Companion'
import { useAgents } from '../hooks/useAgents'
import { AlertCircle, Home, X } from 'lucide-react'

export default function DesktopCompanionPage() {
  const [avatar, setAvatar] = useState<CompanionType>('mochi')
  const [alert, setAlert] = useState<string | null>(null)
  const [isFlyingHome, setIsFlyingHome] = useState(false)
  const { sessions } = useAgents()
  const containerRef = useRef<HTMLDivElement>(null)

  // Load avatar setting
  useEffect(() => {
    window.bridge?.invoke<{ avatar?: CompanionType }>('store:get', 'settings').then((res) => {
      if (res?.avatar) setAvatar(res.avatar)
    })
  }, [])

  // Check for waiting agent alerts
  useEffect(() => {
    const waitingAgent = sessions.find((s) => s.state === 'waiting' && s.pending)
    if (waitingAgent) {
      setAlert(waitingAgent.pending?.summary || 'Agent needs your approval')
      const timer = setTimeout(() => {
        handleFlyHome()
      }, 3500)
      return () => clearTimeout(timer)
    } else {
      setAlert(null)
      return undefined
    }
  }, [sessions])

  // Mouse leave / enter hit-testing for transparent window pass-through
  useEffect(() => {
    const handleMouseMove = (e: MouseEvent) => {
      if (!containerRef.current) return
      const rect = containerRef.current.getBoundingClientRect()
      const centerX = rect.left + rect.width / 2
      const centerY = rect.top + rect.height / 2
      const dist = Math.hypot(e.clientX - centerX, e.clientY - centerY)

      // Only capture mouse within the round companion radius (55px)
      const isOver = dist <= 55
      window.bridge?.send('companion:set-ignore-mouse-events', !isOver)
    }

    window.addEventListener('mousemove', handleMouseMove)
    return () => window.removeEventListener('mousemove', handleMouseMove)
  }, [])

  const handleFlyHome = () => {
    setIsFlyingHome(true)
    setTimeout(() => {
      void window.bridge?.invoke('companion:fly-home')
    }, 380)
  }

  return (
    <>
      <Head>
        <title>Desktop Companion</title>
      </Head>

      <div className="w-screen h-screen overflow-hidden flex items-center justify-center bg-transparent select-none">
        <motion.div
          ref={containerRef}
          initial={{ scale: 0.2, opacity: 0, y: -40 }}
          animate={
            isFlyingHome
              ? { scale: 0.1, opacity: 0, y: -250 }
              : { scale: 1, opacity: 1, y: 0 }
          }
          transition={{ type: 'spring', stiffness: 380, damping: 26 }}
          onDoubleClick={handleFlyHome}
          className="relative flex flex-col items-center justify-center p-3 cursor-grab active:cursor-grabbing group"
          style={{ WebkitAppRegion: 'drag' } as React.CSSProperties}
          title="Drag to move. Double-click to send back to Notch."
        >
          {/* Subtle Ambient Glow Disc */}
          <div className="absolute inset-2 rounded-full bg-gradient-to-tr from-blue-500/10 via-purple-500/15 to-pink-500/10 blur-md pointer-events-none -z-10" />

          {/* Alert Exclamation Orb */}
          <AnimatePresence>
            {alert && (
              <motion.div
                initial={{ scale: 0, y: 10 }}
                animate={{ scale: [1, 1.2, 1], y: 0 }}
                exit={{ scale: 0 }}
                transition={{ duration: 0.5, repeat: Infinity, repeatDelay: 1.5 }}
                className="absolute -top-1 -right-1 z-20 flex items-center justify-center w-6 h-6 rounded-full bg-amber-500 text-black shadow-lg border-2 border-black"
                title={alert}
              >
                <AlertCircle className="w-4 h-4" />
              </motion.div>
            )}
          </AnimatePresence>

          {/* Interactive Companion Avatar */}
          <div className="relative pointer-events-auto">
            <Companion type={avatar} size={84} interactive state={alert ? 'working' : 'default'} />
          </div>

          {/* Hover Controls Pill (Return home or close) */}
          <div
            className="absolute -bottom-3 flex items-center gap-1 px-2 py-0.5 rounded-full bg-black/80 backdrop-blur-md border border-white/10 opacity-0 group-hover:opacity-100 transition-opacity duration-200 pointer-events-auto shadow-xl"
            style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
          >
            <button
              onClick={handleFlyHome}
              className="p-1 rounded-full text-white/70 hover:text-white hover:bg-white/15 transition-all"
              title="Return to Notch"
            >
              <Home className="w-3 h-3" />
            </button>
            <div className="w-px h-2.5 bg-white/20" />
            <button
              onClick={() => void window.bridge?.invoke('companion:fly-home')}
              className="p-1 rounded-full text-white/70 hover:text-rose-400 hover:bg-rose-500/20 transition-all"
              title="Close Companion"
            >
              <X className="w-3 h-3" />
            </button>
          </div>
        </motion.div>
      </div>
    </>
  )
}
