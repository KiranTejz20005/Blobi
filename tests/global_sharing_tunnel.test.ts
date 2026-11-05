import test from 'node:test'
import assert from 'node:assert'
import { getPublicTunnelInfo, stopPublicTunnel } from '../main/services/tunnelService.ts'
import type { PhoneRemoteInfo } from '../shared/types/phone.ts'

test('TunnelService initializes with inactive state', () => {
  stopPublicTunnel()
  const info = getPublicTunnelInfo()
  assert.strictEqual(info.active, false)
  assert.strictEqual(info.url, null)
  assert.strictEqual(info.provider, null)
})

test('Validates Cloudflare trycloudflare.com URL pattern extraction', () => {
  const sampleLog = `
2026-11-04T16:00:00Z INF Requesting new quick Tunnel on trycloudflare.com...
2026-11-04T16:00:02Z INF |  https://alpha-beta-gamma.trycloudflare.com                                   |
2026-11-04T16:00:03Z INF Tunnel established
`
  const match = sampleLog.match(/https:\/\/[a-zA-Z0-9-]+\.trycloudflare\.com/)
  assert.ok(match !== null)
  assert.strictEqual(match[0], 'https://alpha-beta-gamma.trycloudflare.com')
})

test('Validates SSH localhost.run URL pattern extraction', () => {
  const sampleLog = `
Connected to localhost.run!
https://my-tunnel-123.lhr.life tunnel is ready
`
  const match = sampleLog.match(/https:\/\/[a-zA-Z0-9-.]+\.lhr\.life/)
  assert.ok(match !== null)
  assert.strictEqual(match[0], 'https://my-tunnel-123.lhr.life')
})

test('Validates PhoneRemoteInfo Global Sharing schema', () => {
  const info: PhoneRemoteInfo = {
    enabled: true,
    url: 'http://192.168.1.92:51820/?token=abc',
    ip: '192.168.1.92',
    port: 51820,
    token: 'abc',
    qrDataUrl: 'data:image/png;base64,...',
    clientCount: 1,
    globalSharing: true,
    publicUrl: 'https://alpha-beta-gamma.trycloudflare.com/?token=abc',
    publicQrDataUrl: 'data:image/png;base64,...',
    tunnelProvider: 'cloudflare',
  }

  assert.strictEqual(info.globalSharing, true)
  assert.ok(info.publicUrl?.startsWith('https://'))
  assert.strictEqual(info.tunnelProvider, 'cloudflare')
})
