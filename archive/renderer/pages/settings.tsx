import React, { useEffect, useState, useRef } from 'react'
import Head from 'next/head'
import { Download, Upload } from 'lucide-react'
import { SettingsPanel, DEFAULT_SETTINGS, type Settings } from '../components/widgets/SettingsPanel'
import { applyTheme } from '../lib/themes'
import { useAiLimits } from '../hooks/useAiLimits'
import { useScreenTime } from '../hooks/useScreenTime'
import { onStoreChange } from '../lib/store'

export default function SettingsPage() {
  const [mounted, setMounted] = useState(false)
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS)
  const settingsLoaded = useRef(false)

  useEffect(() => {
    setMounted(true)

    // Load initial settings from store
    window.bridge
      ?.invoke<Partial<Settings>>('store:get', 'settings')
      .then((stored) => {
        setSettings((prev) => ({
          ...DEFAULT_SETTINGS,
          ...stored,
        }))
      })
      .catch(() => setSettings(DEFAULT_SETTINGS))
      .finally(() => {
        settingsLoaded.current = true
      })
  }, [])

  // Subscribe to live store changes
  useEffect(() => {
    return onStoreChange<Settings>('settings', (next) => {
      if (next) setSettings((prev) => ({ ...prev, ...next }))
    })
  }, [])

  useEffect(() => {
    applyTheme(settings.theme)
  }, [settings.theme])

  // Persist settings changes
  const handleSettingsChange = (next: Settings) => {
    setSettings(next)
    if (settingsLoaded.current) {
      void window.bridge?.invoke('store:set', 'settings', next)
      void window.bridge?.invoke('settings:start-on-boot', next.startOnBoot)
    }
  }

  // Handle escape to close window
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        void window.bridge?.invoke('settings:close')
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [])

  const screenTime = useScreenTime(true)
  const aiLimits = useAiLimits(true)

  const handleExport = async () => {
    const json = JSON.stringify(settings, null, 2)
    await window.bridge?.invoke('settings:export', json)
  }

  const handleImport = async () => {
    const imported = await window.bridge?.invoke<Partial<Settings> | null>('settings:import')
    if (imported) {
      handleSettingsChange({ ...DEFAULT_SETTINGS, ...imported })
    }
  }

  if (!mounted) {
    return (
      <div suppressHydrationWarning className="flex h-screen w-screen items-center justify-center bg-[#0d0d11] text-white">
        <Head>
          <title>Blobi Settings</title>
        </Head>
      </div>
    )
  }

  return (
    <div suppressHydrationWarning className="flex h-screen w-screen flex-col overflow-hidden bg-[#0d0d11] text-white select-none antialiased">
      <Head>
        <title>Blobi Settings</title>
      </Head>

      {/* Unified macOS Sequoia Window Titlebar */}
      <header
        className="flex h-[46px] shrink-0 items-center justify-between border-b border-white/[0.08] bg-[#141418]/90 px-4 backdrop-blur-2xl"
        style={{ WebkitAppRegion: 'drag' } as React.CSSProperties}
      >
        <div className="flex items-center gap-2.5">
          <div className="squircle grid h-[26px] w-[26px] place-items-center rounded-[8px] bg-gradient-to-tr from-white/15 to-white/5 border border-white/10 shadow-[inset_0_1px_0_rgba(255,255,255,0.25)]">
            <img
              src="/images/logo.png"
              alt="Blobi"
              className="h-full w-full rounded-[7px] object-cover"
            />
          </div>
          <span className="text-[13px] font-semibold tracking-tight text-white/95">Blobi</span>
          <span className="text-[11.5px] font-medium text-white/40">· System Settings</span>
        </div>

        {/* Action Controls (no-drag) with clearance for Windows native window controls */}
        <div
          className="flex items-center gap-2 mr-[142px]"
          style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        >
          <button
            type="button"
            onClick={handleExport}
            title="Export layout to JSON"
            aria-label="Export layout"
            className="flex h-[28px] items-center gap-1.5 rounded-full border border-white/[0.1] bg-white/[0.06] px-3 text-[11.5px] font-medium text-white/75 shadow-sm transition-[background-color,border-color,color,transform] duration-150 ease-out hover:bg-white/[0.12] hover:text-white hover:border-white/20 focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] active:scale-[0.96]"
          >
            <Download size={11} strokeWidth={2.4} />
            <span>Export</span>
          </button>
          <button
            type="button"
            onClick={handleImport}
            title="Import layout from JSON"
            aria-label="Import layout"
            className="flex h-[28px] items-center gap-1.5 rounded-full border border-white/[0.1] bg-white/[0.06] px-3 text-[11.5px] font-medium text-white/75 shadow-sm transition-[background-color,border-color,color,transform] duration-150 ease-out hover:bg-white/[0.12] hover:text-white hover:border-white/20 focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] active:scale-[0.96]"
          >
            <Upload size={11} strokeWidth={2.4} />
            <span>Import</span>
          </button>
        </div>
      </header>

      {/* Main Settings Panel Content Area */}
      <main className="flex-1 min-h-0 overflow-hidden p-6 bg-gradient-to-b from-[#0f0f14] via-[#0c0c10] to-[#09090c]">
        <SettingsPanel
          isStandalone
          settings={settings}
          onChange={handleSettingsChange}
          aiLimits={aiLimits}
          desktimeInstalled={screenTime.installed}
        />
      </main>
    </div>
  )
}
