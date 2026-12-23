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
            <Row id="clipboard-history" title="Clipboard history" detail="Stored in memory only while Blobi runs">
              <Switch label="Remember copies" on={settings.clipboardHistoryEnabled ?? true} onChange={(v) => set('clipboardHistoryEnabled', v)} />
            </Row>
            {(settings.clipboardHistoryEnabled ?? true) && (
              <Row id="clipboard-retention" title="History size">
                <Segmented
                  id="clipboard-max"
                  options={[
                    { id: '10', label: '10' },
                    { id: '15', label: '15' },
                    { id: '25', label: '25' },
                    { id: '40', label: '40' },
                  ] as const}
                  value={String(settings.clipboardHistoryMax ?? 15)}
                  onChange={(v) => set('clipboardHistoryMax', Number(v))}
                />
              </Row>
            )}
          </Group>
        </>
  )
}
