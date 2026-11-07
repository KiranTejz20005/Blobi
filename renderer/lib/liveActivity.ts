/** Things that stay on the bar for as long as they last, unlike a moment. */
export interface Activity {
  /** A screen recorder is running: its name and when it was first seen. */
  recording: { app: string; since: number } | null
  build: { name: string; since: number } | null
  /** A download in progress: its name and the bytes so far. */
  download: { name: string; bytes: number } | null
}

export const NO_ACTIVITY: Activity = { recording: null, build: null, download: null }

export const activityActive = (a?: Activity) => Boolean(a && (a.recording || a.build || a.download))
