import React from 'react'
import { Activity, Bot, Layers, ListTodo, Music, Sparkles, Terminal } from 'lucide-react'
import { WIDGETS, canGoHome, type WidgetId } from '../../../lib/widgets'
import { MAX_AI_PROVIDERS } from '../../widgets/AiOrbs'
import { cardCount, MAX_CARDS } from '../../../lib/glance'
import { Chips, Group, Row, Switch } from '../controls'
import type { SettingsCtx } from '../context'

export const GlanceSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  const { settings, set, desktimeInstalled, choices, selectedLimits, aiCards, count, card, limitBlocked, toggleLimit } = ctx
  return (
      <>
          <Group note={count > MAX_CARDS ? `Only ${MAX_CARDS} cards fit. Turn one off.` : undefined}>
            <Row id="card-companion" title="Companion" icon={<Bot size={14} strokeWidth={2.2} />} tint="bg-ios-green">
              {card('showAvatar', 'Companion')}
            </Row>
            <Row id="card-music" title="Now playing" icon={<Music size={14} strokeWidth={2.2} />} tint="bg-ios-pink">
              {card('showMusic', 'Now playing')}
            </Row>
            <Row id="card-tasks" title="Tasks" icon={<ListTodo size={14} strokeWidth={2.2} />} tint="bg-ios-blue">
              {card('showTasks', 'Tasks')}
            </Row>
            <Row id="card-status" title="Status" detail="Mic, camera, battery and PC usage" icon={<Activity size={14} strokeWidth={2.2} />} tint="bg-ios-red">
              {card('showStatus', 'Status')}
            </Row>
            <Row
              id="home-widgets" title="Widgets on Home"
              detail="Pick the ones to show as cards"
              below={
                <Chips
                  options={WIDGETS.filter((w) => canGoHome(w.id) && (w.id !== 'screen' || desktimeInstalled)).map((w) => ({
                    id: w.id,
                    label: w.label,
                    disabled: !(settings.homeWidgets ?? []).includes(w.id) && cardCount({ ...settings, homeWidgets: [...(settings.homeWidgets ?? []), w.id] }, aiCards) > MAX_CARDS,
                    title: 'Home holds four cards. Turn one off first',
                  }))}
                  value={settings.homeWidgets ?? []}
                  onToggle={(id) => {
                    const list = settings.homeWidgets ?? []
                    set('homeWidgets', list.includes(id as WidgetId) ? list.filter((x) => x !== id) : [...list, id as WidgetId])
                  }}
                />
              }
            />
            <Row id="claude-sessions" title="Claude sessions" detail="Show running sessions in the closed notch, and offer the Agents widget" icon={<Terminal size={14} strokeWidth={2.2} />} tint="bg-ios-orange">
              <Switch label="Claude sessions" on={settings.showAgents ?? false} onChange={(v) => set('showAgents', v)} />
            </Row>
            <Row id="smart-stack" title="Smart Stack" detail="Your small widgets in one card; scroll to flip" icon={<Layers size={14} strokeWidth={2.2} />} tint="bg-ios-indigo">
              {card('showStack', 'Smart Stack')}
            </Row>
            <Row
              id="ai-usage" title="AI usage"
              icon={<Sparkles size={14} strokeWidth={2.2} />}
              tint="bg-ios-purple"
              detail="Claude, Codex and Cursor limits"
              below={
                settings.showAiUsage && choices.length > 0 ? (
                  <Chips
                    options={choices.map(({ key, name }) => {
                      const blocked = limitBlocked(key)
                      return {
                        id: key,
                        label: name,
                        disabled: blocked,
                        title: blocked ? `Up to ${MAX_AI_PROVIDERS} AI tools` : undefined,
                      }
                    })}
                    value={selectedLimits}
                    onToggle={toggleLimit}
                  />
                ) : undefined
              }
            >
              {card('showAiUsage', 'AI usage')}
            </Row>
          </Group>
        </>
  )
}
