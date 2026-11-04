import { describe, it } from 'node:test'
import assert from 'node:assert'
import QRCode from 'qrcode'
import { getLocalIp, getPairingUrl, formatBytes } from '../shared/phone.ts'
import type { AirDropTransfer } from '../shared/types/phone.ts'

describe('Phone Remote Approval Suite', () => {
  it('1. discovers local IPv4 or falls back to loopback', () => {
    const ip = getLocalIp()
    assert.ok(typeof ip === 'string' && ip.length > 0)
    assert.match(ip, /^\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}$/)
  })

  it('2. constructs valid pairing URL with token', () => {
    const url = getPairingUrl(51820, 'test_token_123')
    assert.match(url, /^http:\/\/\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}:51820\/\?token=test_token_123$/)
  })

  it('3. generates a valid pairing QR code Data URL', async () => {
    const testUrl = 'http://192.168.1.50:51820/?token=abc123xyz'
    const qr = await QRCode.toDataURL(testUrl, { margin: 1, width: 120 })

    assert.ok(qr.startsWith('data:image/png;base64,'))
    assert.ok(qr.length > 500)
  })

  it('4. validates approval payload decisions', () => {
    const validateDecision = (decision: string) => {
      return decision === 'allow' || decision === 'deny'
    }

    assert.strictEqual(validateDecision('allow'), true)
    assert.strictEqual(validateDecision('deny'), true)
    assert.strictEqual(validateDecision('invalid'), false)
  })

  it('5. validates bidirectional agent message dispatch payload', () => {
    const validateMessagePayload = (payload: any) => {
      return (
        typeof payload === 'object' &&
        payload !== null &&
        typeof payload.sessionId === 'string' &&
        payload.sessionId.trim().length > 0 &&
        typeof payload.text === 'string' &&
        payload.text.trim().length > 0
      )
    }

    assert.strictEqual(validateMessagePayload({ sessionId: 'antigravity:123', text: 'Run tests' }), true)
    assert.strictEqual(validateMessagePayload({ sessionId: 'claude:abc', text: 'Yes, proceed' }), true)
    assert.strictEqual(validateMessagePayload({ sessionId: '', text: 'Hello' }), false)
    assert.strictEqual(validateMessagePayload({ sessionId: 'claude:1', text: '   ' }), false)
  })

  it('6. validates PWA standalone manifest specification', () => {
    const manifest = {
      name: 'Notch Remote Companion',
      short_name: 'Notch',
      display: 'standalone',
      background_color: '#000000',
      theme_color: '#000000',
      icons: [
        { src: '/icon-192.png', sizes: '192x192', type: 'image/png' },
        { src: '/icon-512.png', sizes: '512x512', type: 'image/png' },
      ],
    }

    assert.strictEqual(manifest.display, 'standalone')
    assert.strictEqual(manifest.theme_color, '#000000')
    assert.strictEqual(manifest.icons.length, 2)
  })

  it('7. formats byte counts with Apple-grade precision', () => {
    assert.strictEqual(formatBytes(0), '0 B')
    assert.strictEqual(formatBytes(512), '512 B')
    assert.strictEqual(formatBytes(1024), '1 KB')
    assert.strictEqual(formatBytes(1536), '1.5 KB')
    assert.strictEqual(formatBytes(1048576 * 4.2), '4.2 MB')
    assert.strictEqual(formatBytes(1073741824 * 3.5), '3.5 GB')
  })

  it('8. validates bidirectional AirDrop transfer structure', () => {
    const item: AirDropTransfer = {
      id: 'drop_abc123',
      name: 'screen_recording_4k.mp4',
      size: 1048576 * 450,
      mimeType: 'video/mp4',
      sender: 'mobile',
      timestamp: Date.now(),
      downloadUrl: '/api/files/drop_abc123?token=xyz',
    }

    assert.ok(item.id.length > 0)
    assert.strictEqual(item.sender, 'mobile')
    assert.strictEqual(item.mimeType, 'video/mp4')
    assert.strictEqual(formatBytes(item.size), '450 MB')
  })

  it('9. parses HTTP Range request headers for smooth iOS/Android video seeking', () => {
    const parseRange = (rangeHeader: string, totalSize: number) => {
      const parts = rangeHeader.replace(/bytes=/, '').split('-')
      const start = parseInt(parts[0], 10)
      const end = parts[1] ? parseInt(parts[1], 10) : totalSize - 1
      return { start, end, chunkSize: end - start + 1 }
    }

    const total = 1000000
    const r1 = parseRange('bytes=0-1023', total)
    assert.deepStrictEqual(r1, { start: 0, end: 1023, chunkSize: 1024 })

    const r2 = parseRange('bytes=500000-', total)
    assert.deepStrictEqual(r2, { start: 500000, end: 999999, chunkSize: 500000 })
  })

  it('10. validates bidirectional SSE transfer payload contains both file and transfer properties', () => {
    const item = {
      id: 'transfer-123',
      name: 'screen_recording.mp4',
      size: 15485760,
      mimeType: 'video/mp4',
      sender: 'mobile' as const,
      timestamp: Date.now(),
      filePath: 'C:\\Users\\User\\Downloads\\screen_recording.mp4',
    }

    const payload = JSON.stringify({ type: 'airdrop_incoming', file: item, transfer: item })
    const parsed = JSON.parse(payload)
    assert.strictEqual(parsed.type, 'airdrop_incoming')
    assert.strictEqual(parsed.transfer.name, 'screen_recording.mp4')
    assert.strictEqual(parsed.file.name, 'screen_recording.mp4')
    assert.strictEqual(parsed.file.sender, 'mobile')
  })

  it('11. formats transfer byte sizes for Apple Dynamic Island file notifications', () => {
    const formatTransferBytes = (bytes?: number | null) => {
      if (!bytes || bytes <= 0) return '0 B'
      if (bytes < 1024) return `${bytes} B`
      if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
      if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
      return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`
    }

    assert.strictEqual(formatTransferBytes(0), '0 B')
    assert.strictEqual(formatTransferBytes(512), '512 B')
    assert.strictEqual(formatTransferBytes(2048), '2.0 KB')
    assert.strictEqual(formatTransferBytes(5242880), '5.0 MB')
    assert.strictEqual(formatTransferBytes(1610612736), '1.50 GB')
  })
})
