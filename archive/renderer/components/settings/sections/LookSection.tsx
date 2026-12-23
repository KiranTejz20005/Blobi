import React from 'react'
import { THEME_LIST, applyTheme } from '../../../lib/themes'
import { Group, Row, Segmented, Switch, halt } from '../controls'
import type { SettingsCtx } from '../context'

export const LookSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  const { settings, set, edge } = ctx
  return (
      <>
          <Group>
            <Row
              id="theme" title="Theme"
              detail="Catppuccin, Tokyo Night, Nord, Dracula, Rosé Pine & Apple"
              below={
                <div className="grid grid-cols-2 gap-2 pt-1 sm:grid-cols-4">
                  {THEME_LIST.map((theme) => {
                    const on = (settings.theme ?? 'apple-dark') === theme.id
                    return (
                      <button
                        key={theme.id}
                        type="button"
                        aria-pressed={on}
                        onClick={(e) => {
                          halt(e)
                          set('theme', theme.id)
                          applyTheme(theme.id)
                        }}
                        className={`group relative flex flex-col items-start gap-1.5 rounded-[12px] p-2.5 text-left transition-all outline-none ${
                          on
                            ? 'bg-white/[0.14] ring-1 ring-white/40 shadow-[0_2px_12px_rgba(0,0,0,0.5)]'
                            : 'bg-white/[0.04] hover:bg-white/[0.09] ring-1 ring-white/[0.06]'
                        }`}
                      >
                        <div className="flex w-full items-center justify-between">
                          <span className="text-[12px] font-semibold leading-none text-white">
                            {theme.name}
                          </span>
                          <div className="flex items-center gap-1">
                            {theme.swatch.map((hex, i) => (
                              <span
                                key={i}
                                className="h-[8px] w-[8px] rounded-full border border-black/20"
                                style={{ background: hex }}
                              />
                            ))}
                          </div>
                        </div>
                        <span className="line-clamp-1 text-[10.5px] leading-tight text-white/50">
                          {theme.family}
                        </span>
                      </button>
                    )
                  })}
                </div>
              }
            />
            <Row id="notch-position" title="Notch position" detail="Where it sits along the top">
              <Segmented
                id="align"
                options={[
                  { id: 'left', label: 'Left' },
                  { id: 'center', label: 'Center' },
                  { id: 'right', label: 'Right' },
                ] as const}
                value={edge}
                onChange={(v) => set('notchAlign', v)}
              />
            </Row>
            <Row id="notch-style" title="Style">
              <Segmented
                id="style"
                options={[
                  { id: 'black', label: 'Default' },
                  { id: 'glass', label: 'Glass' },
                ] as const}
                value={settings.notchStyle}
                onChange={(v) => set('notchStyle', v)}
              />
            </Row>
            <Row id="text-size" title="Text size" detail="Scales the whole notch. Auto follows Windows">
              <Segmented
                id="text-size"
                options={[
                  { id: 'auto', label: 'Auto' },
                  { id: 'default', label: '100%' },
                  { id: 'large', label: '115%' },
                  { id: 'larger', label: '130%' },
                  { id: 'largest', label: '150%' },
                ] as const}
                value={settings.textSize ?? 'auto'}
                onChange={(v) => set('textSize', v)}
              />
            </Row>
            <Row id="music-glow" title="Music glow">
              <Switch label="Ambient glow" on={settings.ambientVideo} onChange={(v) => set('ambientVideo', v)} />
            </Row>
          </Group>
        </>
  )
}
