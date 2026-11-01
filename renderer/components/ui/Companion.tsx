import React from 'react'
import { BotAvatar, botAvatarPalette, type BotAvatarType } from 'bot-avatars'
import { PAL_COLOR, isPal, type PalType } from '../../lib/pals'
import { Pal, type PalState } from './Pal'

export type CompanionType = BotAvatarType | PalType

/** How the package's bots behave everywhere they appear: calm, no idle jumps, a modest turn. */
const CALM = { jumpEvery: 0, turn: 0.7 } as const

/** A companion's own colour, whichever kind it is. */
export const companionColor = (type: CompanionType) => (isPal(type) ? PAL_COLOR[type] : botAvatarPalette[type])

/** One companion, drawn by the package or by NotchForYou's own pals. */
export const Companion: React.FC<{ type: CompanionType; size: number; state?: PalState; interactive?: boolean; paused?: boolean }> = ({ type, size, state = 'default', interactive, paused }) =>
  isPal(type) ? (
    <Pal type={type} size={size} state={state} interactive={interactive} paused={paused} />
  ) : (
    <BotAvatar type={type} size={size} theme="dark" state={state} interactive={interactive} paused={paused} {...CALM} />
  )
