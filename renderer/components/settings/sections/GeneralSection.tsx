import React, { useEffect, useState } from 'react'
import { Group, More, PillButton, Row, Segmented, Switch } from '../controls'
import { LAYOUT_KEYS } from '../types'
import type { SettingsCtx } from '../context'

/** The updater's state, as main/updater.ts reports it. */
type UpdateState = {
  status: 'dev' | 'store' | 'idle' | 'checking' | 'none' | 'error' | 'downloading' | 'ready'
  version: string
  next?: string
  percent?: number
}

/** Version, update status, and the one thing to do about it. */
const UpdateRow: React.FC = () => {
  const [update, setUpdate] = useState<UpdateState | null>(null)
  React.useEffect(() => {
    void window.bridge?.invoke<UpdateState>('update:get').then(setUpdate)
    return window.bridge?.on<UpdateState>('update:state', setUpdate)
  }, [])
  if (!update) return null
  const detail = {
    dev: 'Updates run in the installed app',
    store: 'Updates come from the Microsoft Store',
    idle: undefined,
    checking: 'Checking for updates…',
    none: 'Up to date',
    error: "Couldn't check for updates",
    downloading: `Downloading ${update.next ?? ''} · ${update.percent ?? 0}%`,
    // It installs itself once the PC is left alone for a minute; nothing to press.
    ready: `Version ${update.next} installs when you step away`,
  }[update.status]
  const busy = update.status === 'checking' || update.status === 'downloading' || update.status === 'dev'
  return (
    <Row
      title={`Blobi v${update.version}`}
      detail={detail}
      icon={<img src="/images/logo.png" alt="Blobi" className="h-full w-full rounded-[8px] object-cover" />}
      tint="bg-transparent"
    >
      {update.status !== 'store' && update.status !== 'ready' && (
        <PillButton disabled={busy} onClick={() => void window.bridge?.invoke('update:check')}>
            Check for updates
          </PillButton>
      )}
    </Row>
  )
}

export const GeneralSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  // Deleting screen time is for good, so it takes a second tap, which lapses after a few seconds.
  const [confirmClear, setConfirmClear] = useState(false)
  useEffect(() => {
    if (!confirmClear) return
    const timer = setTimeout(() => setConfirmClear(false), 3500)
    return () => clearTimeout(timer)
  }, [confirmClear])
  const { settings, set, onChange, store, displays, displayOptions, displayValue, shortcut } = ctx
  return (
      <>
          <Group>
            <UpdateRow />
          </Group>
          <Group>
            <Row id="keyboard-shortcut" title="Open with keyboard" detail={shortcut && !shortcut.active && (settings.keyboardShortcut ?? true) ? 'Ctrl + Alt + Space is taken by another app' : 'Ctrl + Alt + Space. Tab moves, Esc closes'}>
              <Switch label="Open with keyboard" on={settings.keyboardShortcut ?? true} onChange={(v) => set('keyboardShortcut', v)} />
            </Row>
            <Row
              id="control-center-shortcut"
              title="Control Center shortcut"
              detail={
                shortcut && shortcut.controlCenterActive === false && (settings.controlCenterShortcut ?? true)
                  ? 'Ctrl + Alt + H is taken by another app'
                  : 'Ctrl + Alt + H opens volume and brightness on the closed notch'
              }
            >
              <Switch label="Control Center shortcut" on={settings.controlCenterShortcut ?? true} onChange={(v) => set('controlCenterShortcut', v)} />
            </Row>
            <Row
              id="hide-notch-shortcut"
              title="Hide notch shortcut"
              detail={
                shortcut && shortcut.hideNotchActive === false && (settings.notchHideShortcut ?? true)
                  ? 'Ctrl + Alt + B is taken by another app'
                  : 'Ctrl + Alt + B shows or hides the notch. You can also use the Blobi icon in the system tray.'
              }
            >
              <Switch label="Hide notch shortcut" on={settings.notchHideShortcut ?? true} onChange={(v) => set('notchHideShortcut', v)} />
            </Row>
          </Group>
          <Group>
            <Row id="layout-file" title="Layout" detail="Which cards are on Home, and their order">
              <span className="flex shrink-0 gap-1.5">
                {(['Export', 'Import'] as const).map((action) => (
                  <PillButton
                    key={action}
                    onClick={() => {
                      if (action === 'Export') {
                        const layout = Object.fromEntries(LAYOUT_KEYS.filter((key) => settings[key] !== undefined).map((key) => [key, settings[key]]))
                        void window.bridge?.invoke('settings:export', JSON.stringify(layout, null, 2))
                      } else {
                        void window.bridge?.invoke<Record<string, unknown> | null>('settings:import').then((file) => {
                          if (file) onChange({ ...settings, ...Object.fromEntries(LAYOUT_KEYS.filter((key) => key in file).map((key) => [key, file[key]])) })
                        })
                      }
                    }}
                  >
                    {action}
                  </PillButton>
                ))}
              </span>
            </Row>
          </Group>
          <Group note="Counts the time you are using this PC, and which app is in front. Kept on this PC only, and kept until you clear it. Window titles are never read.">
            <Row id="screentime-track" title="Screen time" detail="Count your time on this PC, day by day">
              <Switch label="Count screen time" on={settings.trackScreenTime ?? true} onChange={(v) => set('trackScreenTime', v)} />
            </Row>
            <Row id="screentime-clear" title="Clear screen time" detail="Permanently deletes all screen time counted so far">
              <PillButton
                tone="danger"
                onClick={() => {
                  if (!confirmClear) return setConfirmClear(true)
                  setConfirmClear(false)
                  void window.bridge?.invoke('screentime:clear')
                }}
              >
                {confirmClear ? 'Tap again to delete' : 'Clear'}
              </PillButton>
            </Row>
          </Group>
          <Group>
            {store ? (
              <Row id="start-with-windows" title="Start with Windows" detail="Managed in Windows Settings">
                <PillButton onClick={() => void window.bridge?.invoke('settings:open-startup')}>Open</PillButton>
              </Row>
            ) : (
              <Row id="start-with-windows" title="Start with Windows">
                <Switch label="Start with Windows" on={settings.startOnBoot} onChange={(v) => set('startOnBoot', v)} />
              </Row>
            )}
          </Group>
          {displays.length > 1 && (
            <Group>
              <Row id="display" title="Display">
                {displays.length <= 3 ? (
                  <Segmented
                    id="display"
                    options={displayOptions}
                    value={displayValue}
                    onChange={(v) => set('selectedDisplayId', v)}
                  />
                ) : (
                  <select
                    value={displayValue}
                    onChange={(e) => set('selectedDisplayId', e.target.value)}
                    className="h-[24px] max-w-[190px] rounded-[7px] bg-white/[0.1] px-2 text-[11px] font-medium text-white outline-none border border-white/10"
                  >
                    {displayOptions.map((option) => (
                      <option key={option.id} value={option.id} className="bg-[#141418] text-white">
                        {option.label}
                      </option>
                    ))}
                  </select>
                )}
              </Row>
            </Group>
          )}
          <More label="More options">
          <Group>
            <Row id="hide-fullscreen" title="Hide in fullscreen" detail="Videos, games and F11">
              <Switch label="Hide on Fullscreen" on={settings.hideOnFullscreen ?? true} onChange={(v) => set('hideOnFullscreen', v)} />
            </Row>
            {/* Glass needs the notch out of every capture to see what is behind it,
                so under Glass this is on and cannot be turned off. */}
            <Row
              id="hide-screenshots" title="Hide in screenshots"
              detail={settings.notchStyle === 'glass' ? 'Always on with Glass' : 'Also screen recordings and sharing'}
            >
              <Switch
                label="Hide in screenshots"
                on={settings.notchStyle === 'glass' || (settings.hideInScreenshots ?? false)}
                disabled={settings.notchStyle === 'glass'}
                onChange={(v) => set('hideInScreenshots', v)}
              />
            </Row>
            <Row id="shrink-browsers" title="Shrink over browsers" detail="Keeps browser tabs visible">
              <Switch label="Tuck behind browsers" on={settings.tuckForBrowsers ?? false} onChange={(v) => set('tuckForBrowsers', v)} />
            </Row>
            <Row
              id="menu-bar-strip"
              title="Menu bar on the right"
              detail="One strip: Wi‑Fi, Control Center, Focus, and clock at the top right"
            >
              <Switch
                label="Menu bar on the right"
                on={settings.showMenuBarStrip !== false}
                onChange={(v) => set('showMenuBarStrip', v)}
              />
            </Row>
            {(settings.showMenuBarStrip !== false) && (
              <Row id="menu-bar-inset" title="Avoid window buttons" detail="Moves Wi‑Fi & Control Center left when Chrome, Edge, or Cursor is focused">
                <Switch
                  label="Avoid window buttons"
                  on={settings.menuBarAvoidControls !== false}
                  onChange={(v) => set('menuBarAvoidControls', v)}
                />
              </Row>
            )}
          </Group>
          </More>
        </>
  )
}
