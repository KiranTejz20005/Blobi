export interface PhoneRemoteInfo {
  enabled: boolean
  url: string
  ip: string
  port: number
  token: string
  qrDataUrl: string
  clientCount: number
}

export interface PhoneDecisionPayload {
  sessionId: string
  decision: 'allow' | 'deny'
  responseInput?: Record<string, unknown>
}
