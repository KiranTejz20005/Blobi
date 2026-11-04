/**
 * Phone Remote Approval Bridge Server.
 *
 * Runs a local LAN HTTP & SSE server with QR-code pairing, allowing developers
 * to monitor coding agents and approve terminal permissions right from their phone.
 */
import http from 'http'
import crypto from 'crypto'
import QRCode from 'qrcode'
export interface PhoneRemoteHandlers {
  resolvePendingAgent?: (sessionId: string, decision: 'allow' | 'deny', input?: any) => boolean
  getAgentSessionsSnapshot?: () => any[]
}

let phoneHandlers: PhoneRemoteHandlers = {}

export function configurePhoneHandlers(handlers: PhoneRemoteHandlers) {
  phoneHandlers = { ...phoneHandlers, ...handlers }
}
import { getLocalIp, getPairingUrl } from '../../shared/phone'
import type { PhoneRemoteInfo } from '../../shared/types/phone'

let server: http.Server | null = null
let port = 51820
let token = crypto.randomBytes(16).toString('hex')
let sseClients: http.ServerResponse[] = []
let isRunning = false

// Broadcast handler wired in main.ts

export { getLocalIp }

/** Broadcasts updated agent state to all connected mobile clients */
export const broadcastAgentsToPhones = () => {
  if (sseClients.length === 0) return
  const agents = phoneHandlers.getAgentSessionsSnapshot ? phoneHandlers.getAgentSessionsSnapshot() : []
  const payload = `data: ${JSON.stringify(agents)}\n\n`
  for (const client of sseClients) {
    try {
      client.write(payload)
    } catch {}
  }
}

/** HTML & Mobile Web UI served to the phone */
const renderMobileApp = (serverToken: string) => `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">
  <meta name="apple-mobile-web-app-capable" content="yes">
  <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
  <meta name="theme-color" content="#000000">
  <title>NotchForYou Remote</title>
  <style>
    * { box-sizing: border-box; -webkit-tap-highlight-color: transparent; margin: 0; padding: 0; }
    body {
      font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "SF Pro Text", system-ui, sans-serif;
      background: #000000;
      color: #f4f4f5;
      min-height: 100vh;
      display: flex;
      flex-direction: column;
      padding: env(safe-area-inset-top, 20px) 16px env(safe-area-inset-bottom, 20px);
    }
    header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 12px 0 20px;
    }
    .island-badge {
      display: flex;
      align-items: center;
      gap: 8px;
      background: rgba(255, 255, 255, 0.08);
      border: 1px solid rgba(255, 255, 255, 0.12);
      border-radius: 9999px;
      padding: 6px 14px;
      font-size: 13px;
      font-weight: 600;
      letter-spacing: -0.2px;
    }
    .pulse-dot {
      width: 8px;
      height: 8px;
      border-radius: 50%;
      background: #34C759;
      box-shadow: 0 0 10px #34C759;
      animation: pulse 2s infinite;
    }
    @keyframes pulse {
      0%, 100% { opacity: 1; transform: scale(1); }
      50% { opacity: 0.5; transform: scale(0.9); }
    }
    .container {
      display: flex;
      flex-direction: column;
      gap: 16px;
      flex: 1;
    }
    .session-card {
      background: rgba(255, 255, 255, 0.04);
      border: 1px solid rgba(255, 255, 255, 0.08);
      backdrop-filter: blur(24px);
      -webkit-backdrop-filter: blur(24px);
      border-radius: 20px;
      padding: 18px;
      display: flex;
      flex-direction: column;
      gap: 12px;
      transition: all 0.25s ease;
    }
    .session-card.waiting {
      border-color: rgba(255, 159, 10, 0.4);
      box-shadow: 0 0 30px rgba(255, 159, 10, 0.12);
      background: rgba(255, 159, 10, 0.03);
    }
    .card-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
    }
    .agent-name {
      font-size: 16px;
      font-weight: 700;
      letter-spacing: -0.3px;
    }
    .badge {
      font-size: 11px;
      font-weight: 600;
      padding: 3px 8px;
      border-radius: 9999px;
      text-transform: uppercase;
      letter-spacing: 0.5px;
    }
    .badge-working { background: rgba(10, 132, 255, 0.18); color: #0A84FF; }
    .badge-waiting { background: rgba(255, 159, 10, 0.2); color: #FF9F0A; }
    .badge-idle { background: rgba(255, 255, 255, 0.1); color: #a1a1aa; }
    .detail {
      font-size: 13.5px;
      color: rgba(255, 255, 255, 0.7);
      line-height: 1.4;
    }
    .pending-box {
      background: rgba(0, 0, 0, 0.4);
      border: 1px solid rgba(255, 255, 255, 0.1);
      border-radius: 14px;
      padding: 14px;
      margin-top: 4px;
    }
    .pending-title {
      font-size: 12px;
      font-weight: 700;
      color: #FF9F0A;
      text-transform: uppercase;
      letter-spacing: 0.5px;
      margin-bottom: 6px;
    }
    .pending-summary {
      font-size: 14px;
      font-weight: 500;
      color: #ffffff;
      margin-bottom: 14px;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      word-break: break-all;
    }
    .actions {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 10px;
    }
    .btn {
      appearance: none;
      border: none;
      padding: 14px 20px;
      border-radius: 14px;
      font-size: 15px;
      font-weight: 600;
      cursor: pointer;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      transition: transform 0.12s ease, opacity 0.12s ease;
    }
    .btn:active {
      transform: scale(0.96);
      opacity: 0.85;
    }
    .btn-allow {
      background: #34C759;
      color: #000000;
    }
    .btn-deny {
      background: rgba(255, 69, 58, 0.18);
      color: #FF453A;
      border: 1px solid rgba(255, 69, 58, 0.35);
    }
    .custom-input {
      display: flex;
      gap: 8px;
      margin-top: 10px;
    }
    .input-box {
      flex: 1;
      background: rgba(255, 255, 255, 0.08);
      border: 1px solid rgba(255, 255, 255, 0.12);
      border-radius: 12px;
      color: #ffffff;
      padding: 10px 14px;
      font-size: 14px;
      outline: none;
    }
    .btn-send {
      background: #0A84FF;
      color: #ffffff;
      padding: 10px 16px;
      border-radius: 12px;
    }
    .empty-state {
      text-align: center;
      color: rgba(255, 255, 255, 0.4);
      margin-top: 60px;
      font-size: 15px;
    }
  </style>
</head>
<body>
  <header>
    <div class="island-badge">
      <span class="pulse-dot"></span>
      <span>Notch Remote</span>
    </div>
    <span style="font-size: 12px; color: rgba(255,255,255,0.4);">Direct LAN</span>
  </header>

  <main class="container" id="sessions">
    <div class="empty-state">Connecting to NotchForYou…</div>
  </main>

  <script>
    const token = '${serverToken}';
    const container = document.getElementById('sessions');

    function renderAgents(agents) {
      if (!agents || agents.length === 0) {
        container.innerHTML = '<div class="empty-state">No active agent sessions on PC.<br><br>Start Claude Code, Antigravity, or Cursor to control them here.</div>';
        return;
      }

      container.innerHTML = agents.map(agent => {
        const isWaiting = agent.state === 'waiting' && agent.pending;
        const pending = agent.pending;

        return \`
          <div class="session-card \${isWaiting ? 'waiting' : ''}">
            <div class="card-top">
              <span class="agent-name">\${agent.name}</span>
              <span class="badge badge-\${agent.state}">\${agent.state}</span>
            </div>
            <div class="detail">\${agent.detail || agent.title || 'Running'}</div>

            \${isWaiting ? \`
              <div class="pending-box">
                <div class="pending-title">Approval Needed · \${pending.tool || 'Action'}</div>
                <div class="pending-summary">\${pending.summary || 'Approve execution?'}</div>
                <div class="actions">
                  <button class="btn btn-deny" onclick="sendDecision('\${agent.id}', 'deny')">Deny</button>
                  <button class="btn btn-allow" onclick="sendDecision('\${agent.id}', 'allow')">Allow</button>
                </div>
                <div class="custom-input">
                  <input class="input-box" id="input-\${agent.id}" placeholder="Reply or answer…" onkeydown="if(event.key==='Enter') sendReply('\${agent.id}')" />
                  <button class="btn btn-send" onclick="sendReply('\${agent.id}')">Send</button>
                </div>
              </div>
            \` : ''}
          </div>
        \`;
      }).join('');
    }

    async function sendDecision(sessionId, decision) {
      try {
        await fetch('/api/decision?token=' + encodeURIComponent(token), {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ sessionId, decision })
        });
      } catch (err) {
        alert('Failed to send decision: ' + err.message);
      }
    }

    async function sendReply(sessionId) {
      const input = document.getElementById('input-' + sessionId);
      if (!input || !input.value.trim()) return;
      const text = input.value.trim();
      input.value = '';
      try {
        await fetch('/api/message?token=' + encodeURIComponent(token), {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ sessionId, text })
        });
      } catch (err) {
        alert('Failed to send message: ' + err.message);
      }
    }

    // Connect to Server-Sent Events
    const evtSource = new EventSource('/events?token=' + encodeURIComponent(token));
    evtSource.onmessage = (event) => {
      try {
        const agents = JSON.parse(event.data);
        renderAgents(agents);
      } catch (e) {}
    };
    evtSource.onerror = () => {
      container.innerHTML = '<div class="empty-state">Reconnecting to PC…</div>';
    };
  </script>
</body>
</html>`

export function startPhoneRemoteServer(customHandlers?: PhoneRemoteHandlers): Promise<PhoneRemoteInfo> {
  if (customHandlers) configurePhoneHandlers(customHandlers);
  return new Promise((resolve) => {
    if (server && isRunning) {
      void getPhoneRemoteInfo().then(resolve)
      return
    }

    server = http.createServer((req, res) => {
      const url = new URL(req.url ?? '/', `http://127.0.0.1:${port}`)
      const clientToken = url.searchParams.get('token')

      // Authentication check
      if (clientToken !== token) {
        res.writeHead(401, { 'Content-Type': 'text/html' })
        res.end(
          `<!DOCTYPE html><html><body style="background:#000;color:#fff;font-family:system-ui;text-align:center;padding:50px;"><h2>Access Denied</h2><p>Please scan the pairing QR code from NotchForYou on your PC.</p></body></html>`,
        )
        return
      }

      // Root path: Mobile Web Application
      if (url.pathname === '/') {
        res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
        res.end(renderMobileApp(token))
        return
      }

      // SSE Events Stream: Real-time agent status pushing
      if (url.pathname === '/events') {
        res.writeHead(200, {
          'Content-Type': 'text/event-stream',
          'Cache-Control': 'no-cache',
          Connection: 'keep-alive',
        })
        res.write(`data: ${JSON.stringify(phoneHandlers.getAgentSessionsSnapshot ? phoneHandlers.getAgentSessionsSnapshot() : [])}\n\n`)
        sseClients.push(res)

        req.on('close', () => {
          sseClients = sseClients.filter((c) => c !== res)
        })
        return
      }

      // API: Allow / Deny Approval Decision
      if (url.pathname === '/api/decision' && req.method === 'POST') {
        let body = ''
        req.on('data', (c) => (body += c))
        req.on('end', () => {
          try {
            const data = JSON.parse(body)
            const resolved = phoneHandlers.resolvePendingAgent ? phoneHandlers.resolvePendingAgent(data.sessionId, data.decision) : false
            broadcastAgentsToPhones()
            res.writeHead(200, { 'Content-Type': 'application/json' })
            res.end(JSON.stringify({ success: resolved }))
          } catch {
            res.writeHead(400).end()
          }
        })
        return
      }

      // API: Custom Message / Reply
      if (url.pathname === '/api/message' && req.method === 'POST') {
        let body = ''
        req.on('data', (c) => (body += c))
        req.on('end', () => {
          try {
            const data = JSON.parse(body)
            const resolved = phoneHandlers.resolvePendingAgent ? phoneHandlers.resolvePendingAgent(data.sessionId, 'allow', { prompt: data.text, answer: data.text }) : false
            broadcastAgentsToPhones()
            res.writeHead(200, { 'Content-Type': 'application/json' })
            res.end(JSON.stringify({ success: resolved }))
          } catch {
            res.writeHead(400).end()
          }
        })
        return
      }

      res.writeHead(404).end()
    })

    server.on('error', (err: any) => {
      if (err.code === 'EADDRINUSE') {
        port++
        server?.listen(port, '0.0.0.0')
      } else {
        console.error('[PhoneRemote] Server error:', err)
      }
    })

    server.listen(port, '0.0.0.0', async () => {
      isRunning = true
      console.log(`[PhoneRemote] Listening on port ${port}`)
      const info = await getPhoneRemoteInfo()
      resolve(info)
    })
  })
}

export function stopPhoneRemoteServer() {
  if (server) {
    for (const client of sseClients) {
      try {
        client.end()
      } catch {}
    }
    sseClients = []
    server.close()
    server = null
    isRunning = false
  }
}

export async function regeneratePhoneToken(): Promise<PhoneRemoteInfo> {
  token = crypto.randomBytes(16).toString('hex')
  for (const client of sseClients) {
    try {
      client.end()
    } catch {}
  }
  sseClients = []
  return getPhoneRemoteInfo()
}

export async function getPhoneRemoteInfo(): Promise<PhoneRemoteInfo> {
  const url = getPairingUrl(port, token)
  const qrDataUrl = await QRCode.toDataURL(url, {
    margin: 1,
    width: 220,
    color: {
      dark: '#000000',
      light: '#ffffff',
    },
  })

  return {
    enabled: isRunning,
    url,
    ip: getLocalIp(),
    port,
    token,
    qrDataUrl,
    clientCount: sseClients.length,
  }
}
