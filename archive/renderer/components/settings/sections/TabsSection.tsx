import React from 'react'
import { Group, Row, Segmented, Switch } from '../controls'
import { VIEWS } from '../types'
import type { SettingsCtx } from '../context'

export const TabsSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  const { settings, set, hiddenViews, edge, dockNow } = ctx
  return (
      <>
          <Group>
            {VIEWS.map((v) => (
              <Row key={v.id} title={v.label}>
                <Switch
                  label={`${v.label} tab`}
                  on={!hiddenViews.includes(v.id)}
                  onChange={(on) => set('hiddenViews', on ? hiddenViews.filter((x) => x !== v.id) : [...hiddenViews, v.id])}
                />
              </Row>
            ))}
          </Group>
          <Group>
            <Row id="tabs-size" title="Size">
              <Segmented
                id="dock-size"
                options={[
                  { id: 'default', label: 'Default' },
                  { id: 'large', label: 'Large' },
                  { id: 'larger', label: 'Larger' },
                ] as const}
                value={settings.dockSize ?? 'default'}
                onChange={(v) => set('dockSize', v)}
              />
            </Row>
            <Row id="tabs-position" title="Position">
              <Segmented
                id="dock"
                options={[
                  { id: 'left', label: 'Left' },
                  { id: 'bottom', label: 'Bottom' },
                  { id: 'right', label: 'Right' },
                ] as const}
                value={dockNow}
                onChange={(v) => set('dockSide', v)}
                // One side, one thing: a side the apps bar was put on, or the screen's edge, is taken.
                disabled={[...((settings.appsSide ?? 'auto') !== 'auto' && (settings.deskApps ?? 'most') !== 'off' ? [settings.appsSide] : []), edge]}
                disabledTitle="Not available here"
              />
            </Row>
          </Group>
        </>
  )
}
