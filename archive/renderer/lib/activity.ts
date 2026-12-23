/** What the main process reports about the PC (main/ipc/activity.ts), as the page receives it. */
export type ActivityEvent =
  | { kind: 'brightness'; level: number }
  | { kind: 'recording'; app: string | null }
  | { kind: 'build'; name: string | null }
  | { kind: 'notification'; app: string; title: string; body: string }
  | { kind: 'download'; name: string; state: 'active' | 'done'; bytes: number }
