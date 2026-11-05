import React from 'react'
import { Group, Row, Segmented, Switch } from '../controls'
import type { SettingsCtx } from '../context'

export const ClosedSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  const { settings, set, desktimeInstalled } = ctx
  return (
      <>
          <Group>
            <Row id="closed-right" title="Right side">
              <Segmented
                id="right"
                options={[
                  { id: 'time', label: 'Time' },
                  { id: 'ai', label: 'AI usage' },
                  { id: 'screen', label: 'Screen time' },
                ] as const}
                // Kept for safety: if the reading were ever unavailable, the clock stands in.
                value={settings.collapsedRight === 'screen' && !desktimeInstalled ? 'time' : (settings.collapsedRight ?? 'time')}
                onChange={(v) => set('collapsedRight', v)}
                disabled={desktimeInstalled ? [] : ['screen']}
                disabledTitle="Not available"
              />
            </Row>
            <Row id="catch-screenshots" title="Open on screenshot">
              <Switch label="Catch screenshots" on={settings.catchScreenshots ?? true} onChange={(v) => set('catchScreenshots', v)} />
            </Row>
          </Group>
        </>
  )
}
