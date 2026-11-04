import { useState, useEffect, useRef, useCallback } from 'react'
import type { FlowPhase } from '../../shared/types/flow'

// Declare Web Speech API types for TypeScript
declare global {
  interface Window {
    SpeechRecognition?: any
    webkitSpeechRecognition?: any
  }
}

export function useFlowDictation() {
  const [active, setActive] = useState(false)
  const [phase, setPhase] = useState<FlowPhase>('idle')
  const [transcript, setTranscript] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [audioLevel, setAudioLevel] = useState(0)

  const recognitionRef = useRef<any>(null)
  const timerRef = useRef<NodeJS.Timeout | null>(null)
  const animationFrameRef = useRef<number | null>(null)

  // Audio simulator / wave effect while listening
  useEffect(() => {
    if (phase !== 'listening') {
      if (animationFrameRef.current) cancelAnimationFrame(animationFrameRef.current)
      setAudioLevel(0)
      return
    }

    let t = 0
    const updateLevel = () => {
      t += 0.15
      // Simulates organic voice wave variation between 0.3 and 1.0
      const level = 0.35 + Math.sin(t) * 0.25 + Math.sin(t * 2.3) * 0.2 + Math.random() * 0.2
      setAudioLevel(Math.min(1, Math.max(0.15, level)))
      animationFrameRef.current = requestAnimationFrame(updateLevel)
    }

    animationFrameRef.current = requestAnimationFrame(updateLevel)
    return () => {
      if (animationFrameRef.current) cancelAnimationFrame(animationFrameRef.current)
    }
  }, [phase])

  // Stop listening and process result
  const stopAndPaste = useCallback(
    async (finalText?: string) => {
      const textToPaste = (finalText !== undefined ? finalText : transcript).trim()

      if (recognitionRef.current) {
        try {
          recognitionRef.current.stop()
        } catch {}
      }

      if (!textToPaste) {
        setActive(false)
        setPhase('idle')
        setTranscript('')
        return
      }

      setPhase('transcribing')

      // Small beat for Apple-like transition
      setTimeout(async () => {
        setPhase('done')
        try {
          await window.bridge?.invoke('flow:paste', textToPaste, true)
        } catch (e: any) {
          console.error('[Flow] Paste error:', e)
        }

        // Auto fold away after 1.6s
        timerRef.current = setTimeout(() => {
          setActive(false)
          setPhase('idle')
          setTranscript('')
          setError(null)
        }, 1600)
      }, 400)
    },
    [transcript],
  )

  const cancel = useCallback(() => {
    if (recognitionRef.current) {
      try {
        recognitionRef.current.abort()
      } catch {}
    }
    if (timerRef.current) clearTimeout(timerRef.current)
    setActive(false)
    setPhase('idle')
    setTranscript('')
    setError(null)
  }, [])

  // Start speech recognition
  const startListening = useCallback(() => {
    if (timerRef.current) clearTimeout(timerRef.current)
    setError(null)
    setTranscript('')
    setActive(true)
    setPhase('listening')

    const SpeechRec = window.SpeechRecognition || window.webkitSpeechRecognition
    if (!SpeechRec) {
      // Fallback: Web Speech API unavailable in this environment
      setError('Speech recognition unavailable in this window')
      setTranscript('Press Enter to test paste or speak with system mic')
      return
    }

    try {
      const rec = new SpeechRec()
      rec.continuous = true
      rec.interimResults = true
      rec.lang = 'en-US'

      rec.onresult = (event: any) => {
        let interim = ''
        let final = ''
        for (let i = 0; i < event.results.length; ++i) {
          if (event.results[i].isFinal) {
            final += event.results[i][0].transcript
          } else {
            interim += event.results[i][0].transcript
          }
        }
        const combined = (final + ' ' + interim).trim()
        setTranscript(combined)
      }

      rec.onerror = (e: any) => {
        console.warn('[Flow] Speech recognition error:', e.error)
        if (e.error !== 'no-speech') {
          setError(e.error)
        }
      }

      rec.onend = () => {
        // If ended while still active, finalize
        setPhase((prev) => {
          if (prev === 'listening') {
            return 'transcribing'
          }
          return prev
        })
      }

      rec.start()
      recognitionRef.current = rec
    } catch (err: any) {
      console.warn('[Flow] Failed to start recognition:', err)
      setError(err?.message || 'Mic access error')
    }
  }, [])

  const toggle = useCallback(() => {
    if (active) {
      void stopAndPaste()
    } else {
      startListening()
    }
  }, [active, startListening, stopAndPaste])

  // Listen for global shortcut via IPC
  useEffect(() => {
    const unsub = window.bridge?.on?.('flow:toggle', () => {
      toggle()
    })
    return () => {
      unsub?.()
      if (timerRef.current) clearTimeout(timerRef.current)
    }
  }, [toggle])

  return {
    active,
    phase,
    transcript,
    setTranscript,
    error,
    audioLevel,
    startListening,
    stopAndPaste,
    cancel,
    toggle,
  }
}
