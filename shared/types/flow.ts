export type FlowPhase = 'idle' | 'listening' | 'transcribing' | 'done' | 'error'

export interface FlowState {
  active: boolean
  phase: FlowPhase
  text: string
  error?: string
}
