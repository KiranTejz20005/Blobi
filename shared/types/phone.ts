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

export interface AirDropTransfer {
  id: string
  name: string
  size: number
  mimeType: string
  sender: 'mobile' | 'laptop'
  timestamp: number
  filePath?: string
  downloadUrl: string
}
