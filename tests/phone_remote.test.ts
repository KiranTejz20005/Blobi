import { describe, it } from 'node:test'
import assert from 'node:assert'
import QRCode from 'qrcode'
import { getLocalIp, getPairingUrl } from '../shared/phone.ts'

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
})
