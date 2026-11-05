import React from 'react'
import { Chips, Group, Row, Segmented } from '../controls'
import { VIEWS } from '../types'
import type { SettingsCtx } from '../context'

export const AppsSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  const { settings, set, edge, dockNow, appsShown } = ctx
  return (
      <>
          <Group>
            <Row id="apps-show" title="Show">
              <Segmented
                id="apps"
                options={[
                  { id: 'most', label: 'Most used' },
                  { id: 'favorites', label: 'Favourites' },
                  { id: 'off', label: 'Off' },
                ] as const}
                value={settings.deskApps ?? 'most'}
                onChange={(v) => set('deskApps', v)}
              />
            </Row>
            {(settings.deskApps ?? 'most') !== 'off' && (
              <Row id="apps-position" title="Position">
                <Segmented
                  id="apps-side"
                  options={[
                    { id: 'auto', label: 'Auto' },
                    { id: 'left', label: 'Left' },
                    { id: 'bottom', label: 'Bottom' },
                    { id: 'right', label: 'Right' },
                  ] as const}
                  // A side the dock has (older settings) is really auto: show that.
                  value={appsShown}
                  onChange={(v) => set('appsSide', v)}
                  // One side, one thing: the tabs dock's side, or the screen's edge, is taken.
                  disabled={[dockNow, edge]}
                  disabledTitle="Not available here"
                />
              </Row>
            )}
            {(settings.deskApps ?? 'most') !== 'off' && (
              <Row
                id="apps-on" title="Show on"
                below={
                  <Chips
                    options={VIEWS.map((v) => ({ id: v.id, label: v.label }))}
                    value={settings.appsOn ?? ['files']}
                    onToggle={(id) => {
                      const list = settings.appsOn ?? ['files']
                      const next = list.includes(id) ? list.filter((v) => v !== id) : [...list, id]
                      if (next.length) set('appsOn', next)
                    }}
                  />
                }
              />
            )}
          </Group>
          {(settings.deskApps ?? 'most') === 'favorites' && (
            <p className="px-3 text-[11px] leading-snug text-white/50">Add favourites with + on the apps bar.</p>
          )}
        </>
  )
}
