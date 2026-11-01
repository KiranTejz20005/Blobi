/** The companions drawn by NotchForYou itself (the rest come from the bot-avatars package). */
export const PAL_TYPES = ['mochi', 'bun', 'pip', 'toasty', 'jelly', 'cloudy', 'boba', 'pengu', 'waffle'] as const
export type PalType = (typeof PAL_TYPES)[number]

export const isPal = (type: string): type is PalType => (PAL_TYPES as readonly string[]).includes(type)

/** Each pal's own colour: the glow behind it, the focus ring, the accent. */
export const PAL_COLOR: Record<PalType, string> = {
  mochi: '#F4B6C8',
  bun: '#B9A7F2',
  pip: '#FFD84D',
  toasty: '#E8A956',
  jelly: '#A9D8FF',
  cloudy: '#CFE1F7',
  boba: '#E9C9A0',
  pengu: '#7C93C9',
  waffle: '#E5B25D',
}

export const PAL_NAME: Record<PalType, string> = {
  mochi: 'Mochi',
  bun: 'Bun',
  pip: 'Pip',
  toasty: 'Toasty',
  jelly: 'Jelly',
  cloudy: 'Cloudy',
  boba: 'Boba',
  pengu: 'Pengu',
  waffle: 'Waffle',
}
