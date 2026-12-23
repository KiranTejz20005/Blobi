/** Closed-bar label: players often send long pipe-separated titles (YouTube, etc.). */
export const simpleMediaTitle = (title: string, artist = '') => {
  const fromTitle = title.trim().split(/\s*[|｜]\s*/)[0]?.trim()
  if (fromTitle) return fromTitle
  const fromArtist = artist.trim()
  if (fromArtist) return fromArtist.split(/\s*[|｜]\s*/)[0]?.trim() || fromArtist
  return 'Playing'
}
