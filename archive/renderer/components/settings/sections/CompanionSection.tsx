import React from 'react'
import { motion } from 'motion/react'
import { Companion } from '../../ui/Companion'
import { ImagePlus } from 'lucide-react'
import { COMPANION_MODES, COMPANION_SLEEPS } from '../../widgets/CompanionTile'
import { Group, Row, Segmented, halt, spring } from '../controls'
import { BOTS } from '../types'
import type { SettingsCtx } from '../context'

export const CompanionSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  const { settings, set, desktimeInstalled, photo, pick } = ctx
  return (
      <>
          <Group>
            <Row
              id="companion-character" title="Character"
              below={
                <div className="-ml-1 flex items-center gap-0.5">
                  {BOTS.map((bot) => (
                    <button
                      key={bot}
                      type="button"
                      aria-label={bot}
                      aria-pressed={settings.avatar === bot}
                      onClick={(event) => {
                        halt(event)
                        set('avatar', bot)
                      }}
                      className="relative grid h-[32px] w-[32px] place-items-center rounded-full"
                    >
                      {settings.avatar === bot && <motion.span layoutId="avatar-choice" transition={spring} className="absolute inset-0 rounded-full bg-white/[0.14]" />}
                      <span className={`relative transition-opacity ${settings.avatar === bot ? '' : 'opacity-55 hover:opacity-100'}`}>
                        <Companion type={bot} size={22} interactive={false} paused={settings.avatar !== bot} />
                      </span>
                    </button>
                  ))}
                  <button
                    type="button"
                    aria-label={photo ? 'Your photo. Click again to change it' : 'Use your own photo'}
                    title={photo ? 'Your photo. Click again to change it' : 'Use your own photo'}
                    onClick={async (event) => {
                      halt(event)
                      if (!photo || settings.avatar === 'photo') {
                        if (!(await pick())) return
                      }
                      set('avatar', 'photo')
                    }}
                    className="relative grid h-[32px] w-[32px] place-items-center rounded-full"
                  >
                    {settings.avatar === 'photo' && <motion.span layoutId="avatar-choice" transition={spring} className="absolute inset-0 rounded-full bg-white/[0.14]" />}
                    {photo ? (
                      <img src={photo} alt="" className="relative h-[22px] w-[22px] rounded-full object-cover" />
                    ) : (
                      <ImagePlus size={15} strokeWidth={1.8} className="relative text-white/70" />
                    )}
                  </button>
                </div>
              }
            />
            <Row id="companion-mode" title="Mode">
              <Segmented
                id="mode"
                options={COMPANION_MODES}
                value={settings.companionMode === 'screen' && !desktimeInstalled ? 'focus' : settings.companionMode}
                onChange={(v) => set('companionMode', v)}
                disabled={desktimeInstalled ? [] : ['screen']}
                disabledTitle="Not available"
              />
            </Row>
            <Row id="companion-sleep" title="Sleep">
              <Segmented id="sleeps" options={COMPANION_SLEEPS} value={settings.companionSleeps ?? 'time'} onChange={(v) => set('companionSleeps', v)} />
            </Row>
          </Group>
        </>
  )
}
