/**
 * Phone Remote Approval Bridge Server & Mobile Dynamic Island PWA.
 *
 * Runs a local LAN HTTP & SSE server with QR-code pairing, allowing developers
 * to monitor coding agents, chat with Antigravity / Claude Code in real-time,
 * and approve terminal permissions right from their mobile phone with an authentic
 * Apple Dynamic Island experience.
 */
import http from 'http'
import crypto from 'crypto'
import fs from 'fs'
import path from 'path'
import os from 'os'
import { BrowserWindow } from 'electron'
import QRCode from 'qrcode'
import archiver from 'archiver'
import { getLocalIp, getPairingUrl } from '../../shared/phone'
import type { PhoneRemoteInfo, AirDropTransfer } from '../../shared/types/phone'
import { startPublicTunnel, stopPublicTunnel, getPublicTunnelInfo } from './tunnelService'

export type { AirDropTransfer }

export interface PhoneRemoteHandlers {
  resolvePendingAgent?: (sessionId: string, decision: 'allow' | 'deny', input?: any) => boolean
  getAgentSessionsSnapshot?: () => any[]
  sendAgentMessage?: (sessionId: string, text: string) => Promise<boolean> | boolean
  getTranscript?: (sessionId: string) => any[]
}

let phoneHandlers: PhoneRemoteHandlers = {}

export function configurePhoneHandlers(handlers: PhoneRemoteHandlers) {
  phoneHandlers = { ...phoneHandlers, ...handlers }
}

let server: http.Server | null = null
let port = 51820
let token = crypto.randomBytes(16).toString('hex')
let sseClients: http.ServerResponse[] = []
let isRunning = false
let transfers: AirDropTransfer[] = []

export { getLocalIp }

export const getDropDirectory = (): string => {
  const home = os.homedir()
  const dir = path.join(home, 'Downloads', 'NotchDrops')
  if (!fs.existsSync(dir)) {
    try {
      fs.mkdirSync(dir, { recursive: true })
    } catch {}
  }
  return dir
}

export const getSafeFilePath = (dir: string, baseName: string): string => {
  const cleanName = path.basename(baseName).replace(/[/\\?%*:|"<>]/g, '_')
  const ext = path.extname(cleanName)
  const stem = path.basename(cleanName, ext) || 'file'
  let target = path.join(dir, cleanName)
  let count = 1
  while (fs.existsSync(target)) {
    target = path.join(dir, `${stem} (${count})${ext}`)
    count++
  }
  return target
}

export const getMimeType = (filename: string): string => {
  const ext = path.extname(filename).toLowerCase()
  const map: Record<string, string> = {
    '.png': 'image/png',
    '.jpg': 'image/jpeg',
    '.jpeg': 'image/jpeg',
    '.gif': 'image/gif',
    '.webp': 'image/webp',
    '.svg': 'image/svg+xml',
    '.mp4': 'video/mp4',
    '.mov': 'video/quicktime',
    '.webm': 'video/webm',
    '.mkv': 'video/x-matroska',
    '.mp3': 'audio/mpeg',
    '.m4a': 'audio/mp4',
    '.wav': 'audio/wav',
    '.ogg': 'audio/ogg',
    '.pdf': 'application/pdf',
    '.zip': 'application/zip',
    '.tar': 'application/x-tar',
    '.gz': 'application/gzip',
    '.7z': 'application/x-7z-compressed',
    '.json': 'application/json',
    '.txt': 'text/plain',
    '.md': 'text/markdown',
    '.csv': 'text/csv',
    '.html': 'text/html',
    '.js': 'text/javascript',
    '.ts': 'text/plain',
    '.apk': 'application/vnd.android.package-archive',
    '.exe': 'application/vnd.microsoft.portable-executable',
    '.dmg': 'application/x-apple-diskimage',
  }
  return map[ext] || 'application/octet-stream'
}

export const getTransfers = (): AirDropTransfer[] => {
  return [...transfers]
}

export const addTransfer = (item: AirDropTransfer) => {
  transfers.unshift(item)
  if (transfers.length > 1000) transfers = transfers.slice(0, 1000)
}

export const broadcastTransfer = (item: AirDropTransfer) => {
  const payload = `data: ${JSON.stringify({ type: 'airdrop_incoming', file: item, transfer: item })}\n\n`
  for (const client of sseClients) {
    try {
      client.write(payload)
    } catch {}
  }
  for (const win of BrowserWindow.getAllWindows()) {
    if (!win.isDestroyed()) {
      win.webContents.send('phone:file-received', item)
    }
  }
}

/** Recursively lists every file under a directory (symlinks skipped). */
const walkDirectory = (root: string): string[] => {
  const out: string[] = []
  const stack = [root]
  while (stack.length) {
    const dir = stack.pop() as string
    let entries: fs.Dirent[] = []
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true })
    } catch {
      continue
    }
    for (const entry of entries) {
      const full = path.join(dir, entry.name)
      if (entry.isDirectory()) stack.push(full)
      else if (entry.isFile()) out.push(full)
    }
  }
  return out.sort()
}

/** Hard cap for any single transfer (file, folder contents, or upload): 10 GB. */
export const MAX_TRANSFER_BYTES = 10 * 1024 * 1024 * 1024

interface FolderSession {
  dir: string
  name: string
  bytes: number
  files: number
}

/** In-flight folder uploads from other devices, keyed by the page's session id. */
const folderSessions = new Map<string, FolderSession>()

const cleanSegment = (segment: string): string => segment.replace(/[<>:"|?*\x00-\x1f]/g, '_').trim()

const getFolderSession = (sessionId: string, folderName: string): FolderSession => {
  const existing = folderSessions.get(sessionId)
  if (existing) return existing
  const name = cleanSegment(path.basename(folderName)) || 'Folder'
  const dir = getSafeFilePath(getDropDirectory(), name)
  fs.mkdirSync(dir, { recursive: true })
  const session: FolderSession = { dir, name: path.basename(dir), bytes: 0, files: 0 }
  folderSessions.set(sessionId, session)
  return session
}

/** Maps a client-supplied relative path into the folder, refusing anything that escapes it. */
const resolveInsideFolder = (root: string, rel: string): string | null => {
  const segments = rel
    .split(/[\\/]+/)
    .map(cleanSegment)
    .filter((s) => s && s !== '.')
  if (segments.length === 0 || segments.includes('..')) return null
  const full = path.resolve(root, ...segments)
  return full.startsWith(path.resolve(root) + path.sep) ? full : null
}

export interface OutboundResult {
  items: AirDropTransfer[]
  errors: string[]
}

const getZipDirectory = (): string => {
  const dir = path.join(os.tmpdir(), 'Blobi-zips')
  try {
    fs.mkdirSync(dir, { recursive: true })
  } catch {}
  return dir
}

/** Streams a folder into a compressed .zip (zip64-capable) and resolves with its path. */
const zipDirectory = (folder: string, files: string[]): Promise<string> =>
  new Promise((resolve, reject) => {
    const folderName = path.basename(folder) || 'folder'
    const zipPath = getSafeFilePath(getZipDirectory(), `${folderName}.zip`)
    const output = fs.createWriteStream(zipPath)
    const archive = archiver('zip', { zlib: { level: 6 }, forceZip64: false })
    const fail = (err: Error) => {
      try {
        output.destroy()
        fs.rmSync(zipPath, { force: true })
      } catch {}
      reject(err)
    }
    output.on('close', () => resolve(zipPath))
    output.on('error', fail)
    archive.on('error', fail)
    archive.on('warning', (err) => {
      if ((err as any).code !== 'ENOENT') fail(err)
    })
    archive.pipe(output)
    for (const file of files) {
      const rel = path.relative(folder, file).split(path.sep).join('/')
      archive.file(file, { name: `${folderName}/${rel}` })
    }
    // Empty folders still produce a valid archive containing the folder entry.
    if (files.length === 0) archive.append('', { name: `${folderName}/` })
    archive.finalize().catch(fail)
  })

const sizeOfFiles = (files: string[]): number => {
  let total = 0
  for (const f of files) {
    try {
      total += fs.statSync(f).size
    } catch {}
  }
  return total
}

/**
 * Registers a file OR a folder for transfer. A folder is compressed into a
 * single .zip (structure preserved) and sent as one file. Anything over 10 GB
 * is rejected with an error message instead of being sent.
 */
export const registerOutboundPath = async (targetPath: string): Promise<OutboundResult> => {
  const result: OutboundResult = { items: [], errors: [] }
  if (!fs.existsSync(targetPath)) return result
  const name = path.basename(targetPath)
  const limitMsg = `${name} exceeds the 10 GB transfer limit`

  if (!fs.statSync(targetPath).isDirectory()) {
    if (fs.statSync(targetPath).size > MAX_TRANSFER_BYTES) {
      result.errors.push(limitMsg)
      return result
    }
    const item = registerOutboundFile(targetPath)
    if (item) result.items.push(item)
    return result
  }

  const files = walkDirectory(targetPath)
  if (sizeOfFiles(files) > MAX_TRANSFER_BYTES) {
    result.errors.push(limitMsg)
    return result
  }
  try {
    const zipPath = await zipDirectory(targetPath, files)
    if (fs.statSync(zipPath).size > MAX_TRANSFER_BYTES) {
      fs.rmSync(zipPath, { force: true })
      result.errors.push(limitMsg)
      return result
    }
    const item = registerOutboundFile(zipPath)
    if (item) result.items.push(item)
  } catch (err: any) {
    result.errors.push(`Could not zip ${name}: ${err?.message || err}`)
  }
  return result
}

export const registerOutboundFile = (filePath: string, displayName?: string): AirDropTransfer | null => {
  if (!fs.existsSync(filePath)) return null
  const stat = fs.statSync(filePath)
  if (stat.isDirectory()) return null
  const name = displayName || path.basename(filePath)
  const fileId = crypto.randomUUID()
  const mimeType = getMimeType(name)
  const item: AirDropTransfer = {
    id: fileId,
    name,
    size: stat.size,
    mimeType,
    sender: 'laptop',
    timestamp: Date.now(),
    filePath,
    downloadUrl: `/api/files/${fileId}?token=${token}`,
  }
  addTransfer(item)
  broadcastTransfer(item)
  return item
}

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

/** Parses Cookie header into key-value map */
function parseCookies(cookieHeader?: string): Record<string, string> {
  const map: Record<string, string> = {}
  if (!cookieHeader) return map
  for (const part of cookieHeader.split(';')) {
    const [key, ...val] = part.trim().split('=')
    if (key) map[key] = decodeURIComponent(val.join('='))
  }
  return map
}

/** SVG Vector Icon for PWA and Mobile Splash */
const ICON_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <defs>
    <linearGradient id="bgGrad" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#000000"/>
      <stop offset="100%" stop-color="#0d0d11"/>
    </linearGradient>
    <radialGradient id="glowGrad" cx="50%" cy="30%" r="50%">
      <stop offset="0%" stop-color="#0A84FF" stop-opacity="0.3"/>
      <stop offset="100%" stop-color="#000000" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="512" height="512" rx="112" fill="url(#bgGrad)"/>
  <rect width="512" height="512" rx="112" fill="url(#glowGrad)"/>
  <rect x="16" y="16" width="480" height="480" rx="96" fill="none" stroke="rgba(255,255,255,0.12)" stroke-width="4"/>
  
  <!-- Apple Dynamic Island Pill -->
  <rect x="76" y="60" width="360" height="92" rx="46" fill="#0A0A0C" stroke="rgba(255,255,255,0.2)" stroke-width="3"/>
  
  <!-- Companion Avatar inside Island -->
  <circle cx="128" cy="106" r="26" fill="#1C1C1E" stroke="rgba(255,255,255,0.22)" stroke-width="2"/>
  <ellipse cx="122" cy="104" rx="3.5" ry="5.5" fill="#38BDF8"/>
  <ellipse cx="134" cy="104" rx="3.5" ry="5.5" fill="#38BDF8"/>
  <path d="M 123 115 Q 128 120 133 115" stroke="#ffffff" stroke-width="2" fill="none" stroke-linecap="round"/>
  
  <!-- Activity bar & Green Status Indicator -->
  <rect x="172" y="98" width="140" height="16" rx="8" fill="rgba(255,255,255,0.15)"/>
  <circle cx="390" cy="106" r="9" fill="#34C759"/>
  
  <!-- Large Central Companion Mascot -->
  <circle cx="256" cy="324" r="120" fill="#141417" stroke="rgba(255,255,255,0.18)" stroke-width="5"/>
  <ellipse cx="216" cy="304" rx="14" ry="22" fill="#38BDF8"/>
  <ellipse cx="296" cy="304" rx="14" ry="22" fill="#38BDF8"/>
  <ellipse cx="219" cy="300" rx="5" ry="8" fill="#ffffff"/>
  <ellipse cx="299" cy="300" rx="5" ry="8" fill="#ffffff"/>
  <circle cx="196" cy="328" r="10" fill="rgba(244,114,182,0.45)"/>
  <circle cx="316" cy="328" r="10" fill="rgba(244,114,182,0.45)"/>
  <path d="M 226 358 Q 256 390 286 358" stroke="#ffffff" stroke-width="7" fill="none" stroke-linecap="round"/>
</svg>`

let icon192Buffer: Buffer | null = null
let icon512Buffer: Buffer | null = null

function getIconBuffer(size: 192 | 512): Buffer {
  if (size === 192 && icon192Buffer) return icon192Buffer
  if (size === 512 && icon512Buffer) return icon512Buffer

  const baseDir = typeof __dirname !== 'undefined' ? __dirname : process.cwd()
  const candidates = [
    path.join(process.cwd(), 'resources', `phone-icon-${size}.png`),
    path.join(baseDir, '..', '..', 'resources', `phone-icon-${size}.png`),
    path.join(baseDir, '..', 'resources', `phone-icon-${size}.png`),
    path.join(process.cwd(), 'resources', 'icon.png'),
  ]

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      try {
        const buf = fs.readFileSync(candidate)
        if (size === 192) icon192Buffer = buf
        else icon512Buffer = buf
        return buf
      } catch {}
    }
  }

  return Buffer.from(ICON_SVG)
}

/** PWA Service Worker for standalone caching and install prompts */
const SERVICE_WORKER_JS = `
const CACHE_NAME = 'notch-remote-v3';
const STATIC_ASSETS = ['/manifest.json', '/icon-192.png', '/icon-512.png', '/icon.svg'];

self.addEventListener('install', (event) => {
  self.skipWaiting();
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(STATIC_ASSETS).catch(() => {}))
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
    ).then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  // Pass-through real-time SSE stream, API calls, and HTML navigation
  if (url.pathname === '/events' || url.pathname.startsWith('/api/') || url.pathname === '/') {
    event.respondWith(fetch(event.request));
    return;
  }
  event.respondWith(
    caches.match(event.request).then((cached) => cached || fetch(event.request).catch(() => cached))
  );
});
`

/** Web App Manifest for Android Chrome WebAPK & iOS Home Screen standalone launch */
const renderManifest = (serverToken: string) => JSON.stringify(
  {
    name: 'Notch Remote Companion',
    short_name: 'Notch',
    description: 'Apple-grade Dynamic Island Remote companion for coding agents',
    start_url: `/?token=${encodeURIComponent(serverToken)}`,
    scope: '/',
    display: 'standalone',
    display_override: ['window-controls-overlay', 'standalone', 'minimal-ui'],
    background_color: '#000000',
    theme_color: '#000000',
    orientation: 'portrait-primary',
    icons: [
      {
        src: '/icon-192.png',
        sizes: '192x192',
        type: 'image/png',
        purpose: 'any maskable',
      },
      {
        src: '/icon-512.png',
        sizes: '512x512',
        type: 'image/png',
        purpose: 'any maskable',
      },
      {
        src: '/icon.svg',
        sizes: 'any',
        type: 'image/svg+xml',
      },
    ],
  },
  null,
  2,
)

/** HTML & Mobile Web UI served to the phone with Apple Dynamic Island and Full Agent Chat */
const renderMobileApp = (serverToken: string) => `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">
  <meta name="mobile-web-app-capable" content="yes">
  <meta name="apple-mobile-web-app-capable" content="yes">
  <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
  <meta name="apple-mobile-web-app-title" content="Notch Remote">
  <meta name="theme-color" content="#000000">
  <link rel="manifest" href="/manifest.json?token=${serverToken}">
  <link rel="apple-touch-icon" href="/icon-192.png">
  <link rel="icon" type="image/svg+xml" href="/icon.svg">
  <title>Notch Remote</title>
  <style>
    * { box-sizing: border-box; -webkit-tap-highlight-color: transparent; margin: 0; padding: 0; }
    :root {
      --bg: #000000;
      --card-bg: rgba(255, 255, 255, 0.04);
      --card-border: rgba(255, 255, 255, 0.09);
      --card-blur: 28px;
      --apple-blue: #0A84FF;
      --apple-green: #34C759;
      --apple-orange: #FF9F0A;
      --apple-red: #FF453A;
      --apple-purple: #AF52DE;
      --text-primary: #F5F5F7;
      --text-secondary: rgba(235, 235, 245, 0.6);
      --spring: cubic-bezier(0.16, 1, 0.3, 1);
    }
    body {
      font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "SF Pro Text", system-ui, sans-serif;
      background: var(--bg);
      color: var(--text-primary);
      min-height: 100vh;
      display: flex;
      flex-direction: column;
      padding: max(env(safe-area-inset-top), 16px) 16px max(env(safe-area-inset-bottom), 24px);
      overflow-x: hidden;
      user-select: none;
      -webkit-user-select: none;
    }

    /* Ambient Dynamic Island Backlight */
    .ambient-glow {
      position: fixed;
      top: 0;
      left: 50%;
      transform: translateX(-50%);
      width: 260px;
      height: 110px;
      background: radial-gradient(circle, rgba(10, 132, 255, 0.28) 0%, rgba(0,0,0,0) 75%);
      filter: blur(44px);
      pointer-events: none;
      z-index: 10;
      transition: background 0.6s ease, opacity 0.4s ease;
      opacity: 0.8;
    }
    .ambient-glow.waiting { background: radial-gradient(circle, rgba(255, 159, 10, 0.45) 0%, rgba(0,0,0,0) 75%); }
    .ambient-glow.working { background: radial-gradient(circle, rgba(10, 132, 255, 0.38) 0%, rgba(0,0,0,0) 75%); }
    .ambient-glow.done { background: radial-gradient(circle, rgba(52, 199, 89, 0.38) 0%, rgba(0,0,0,0) 75%); }
    .ambient-glow.idle { background: radial-gradient(circle, rgba(175, 82, 222, 0.25) 0%, rgba(0,0,0,0) 75%); }

    /* Top Notch Header & Dynamic Island Wrapper */
    header {
      position: sticky;
      top: 0;
      z-index: 50;
      display: flex;
      flex-direction: column;
      align-items: center;
      margin-bottom: 18px;
    }

    /* Authentic Apple Dynamic Island */
    .dynamic-island {
      position: relative;
      background: #000000;
      border: 1px solid rgba(255, 255, 255, 0.16);
      border-radius: 9999px;
      width: 232px;
      height: 40px;
      box-shadow: 0 12px 34px rgba(0, 0, 0, 0.9), inset 0 1px 0 rgba(255, 255, 255, 0.18);
      cursor: pointer;
      overflow: hidden;
      transition: width 0.42s var(--spring), height 0.42s var(--spring), border-radius 0.42s var(--spring), box-shadow 0.3s ease;
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 0 12px;
    }
    .dynamic-island:active {
      transform: scale(0.985);
    }

    /* Dynamic Island: Expanded State */
    .dynamic-island.expanded {
      width: calc(100% - 8px);
      max-width: 440px;
      height: 168px;
      border-radius: 34px;
      padding: 16px 18px;
      flex-direction: column;
      justify-content: space-between;
      box-shadow: 0 20px 48px rgba(0, 0, 0, 0.95), 0 0 0 1px rgba(255, 255, 255, 0.18);
    }

    /* Compact View inside Island */
    .island-compact-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      width: 100%;
      height: 100%;
    }
    .dynamic-island.expanded .island-compact-row {
      display: none;
    }

    .island-left {
      display: flex;
      align-items: center;
      gap: 9px;
    }
    .island-right {
      display: flex;
      align-items: center;
      gap: 8px;
    }

    /* Live SVG Animated Companion Mascot */
    .companion-avatar {
      width: 24px;
      height: 24px;
      border-radius: 50%;
      display: flex;
      align-items: center;
      justify-content: center;
      position: relative;
    }
    .blinking-eye {
      animation: blink 4s infinite ease-in-out;
      transform-origin: center;
    }
    @keyframes blink {
      0%, 92%, 100% { transform: scaleY(1); }
      96% { transform: scaleY(0.1); }
    }

    .island-label {
      font-size: 13px;
      font-weight: 600;
      letter-spacing: -0.2px;
      color: #FFFFFF;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      max-width: 120px;
    }

    /* Live Animated Equalizer Waveform */
    .waveform {
      display: flex;
      align-items: center;
      gap: 2.5px;
      height: 14px;
    }
    .eq-bar {
      width: 2.5px;
      height: 5px;
      border-radius: 9999px;
      background: var(--apple-green);
      transition: background 0.3s ease;
    }
    .dynamic-island.working .eq-bar {
      background: var(--apple-blue);
      animation: dance 0.8s ease-in-out infinite alternate;
    }
    .dynamic-island.waiting .eq-bar {
      background: var(--apple-orange);
      animation: dance 0.5s ease-in-out infinite alternate;
    }
    .dynamic-island.done .eq-bar {
      background: var(--apple-green);
      height: 8px;
    }
    .dynamic-island.idle .eq-bar {
      background: rgba(255, 255, 255, 0.3);
      height: 4px;
    }
    .eq-bar:nth-child(1) { animation-delay: 0.1s; }
    .eq-bar:nth-child(2) { animation-delay: 0.28s; }
    .eq-bar:nth-child(3) { animation-delay: 0.18s; }
    .eq-bar:nth-child(4) { animation-delay: 0.35s; }

    @keyframes dance {
      0% { height: 3px; }
      100% { height: 14px; }
    }

    .pulse-dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: var(--apple-green);
      box-shadow: 0 0 8px var(--apple-green);
    }
    .pulse-dot.working { background: var(--apple-blue); box-shadow: 0 0 8px var(--apple-blue); animation: pulse 1.6s infinite; }
    .pulse-dot.waiting { background: var(--apple-orange); box-shadow: 0 0 10px var(--apple-orange); animation: pulse 0.9s infinite; }
    .pulse-dot.idle { background: rgba(255, 255, 255, 0.4); box-shadow: none; }
    @keyframes pulse {
      0%, 100% { opacity: 1; transform: scale(1); }
      50% { opacity: 0.45; transform: scale(0.9); }
    }

    /* Expanded View Details inside Island */
    .island-expanded-view {
      display: none;
      flex-direction: column;
      width: 100%;
      height: 100%;
      justify-content: space-between;
      animation: fadeIn 0.25s ease forwards;
    }
    .dynamic-island.expanded .island-expanded-view {
      display: flex;
    }
    @keyframes fadeIn {
      from { opacity: 0; transform: translateY(-4px); }
      to { opacity: 1; transform: translateY(0); }
    }

    .exp-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
    }
    .exp-left {
      display: flex;
      align-items: center;
      gap: 12px;
      overflow: hidden;
    }
    .exp-title {
      font-size: 15px;
      font-weight: 700;
      color: #FFFFFF;
      letter-spacing: -0.3px;
    }
    .exp-sub {
      font-size: 12.5px;
      color: var(--text-secondary);
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      margin-top: 1px;
    }
    .exp-pill {
      font-size: 11px;
      font-weight: 700;
      padding: 3px 9px;
      border-radius: 9999px;
      text-transform: uppercase;
      letter-spacing: 0.5px;
      background: rgba(255, 255, 255, 0.12);
      color: #FFFFFF;
      shrink: 0;
    }
    .exp-actions {
      display: flex;
      gap: 8px;
      margin-top: 8px;
    }
    .exp-btn {
      flex: 1;
      appearance: none;
      border: none;
      padding: 10px 14px;
      border-radius: 14px;
      font-size: 13px;
      font-weight: 600;
      cursor: pointer;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      transition: transform 0.12s ease, opacity 0.12s ease;
    }
    .exp-btn:active { transform: scale(0.96); }
    .exp-btn-chat { background: var(--apple-blue); color: #FFFFFF; }
    .exp-btn-close { background: rgba(255, 255, 255, 0.12); color: rgba(255, 255, 255, 0.85); }

    /* Install Standalone PWA Pill Banner */
    .install-banner {
      display: flex;
      align-items: center;
      justify-content: space-between;
      background: linear-gradient(135deg, rgba(255,255,255,0.06), rgba(255,255,255,0.02));
      border: 1px solid rgba(255, 255, 255, 0.1);
      border-radius: 18px;
      padding: 12px 14px;
      margin-bottom: 16px;
      backdrop-filter: blur(16px);
      -webkit-backdrop-filter: blur(16px);
    }
    .install-banner-left {
      display: flex;
      align-items: center;
      gap: 10px;
    }
    .install-banner-icon {
      font-size: 20px;
    }
    .install-banner-text {
      display: flex;
      flex-direction: column;
    }
    .install-banner-title {
      font-size: 13px;
      font-weight: 600;
      color: #FFFFFF;
    }
    .install-banner-desc {
      font-size: 11px;
      color: var(--text-secondary);
    }
    .btn-install {
      appearance: none;
      border: none;
      background: #FFFFFF;
      color: #000000;
      font-weight: 700;
      font-size: 12px;
      padding: 6px 14px;
      border-radius: 9999px;
      cursor: pointer;
    }

    /* Filter Tabs */
    .filter-tabs {
      display: flex;
      gap: 8px;
      margin-bottom: 14px;
      overflow-x: auto;
      scrollbar-width: none;
    }
    .filter-tabs::-webkit-scrollbar { display: none; }
    .filter-tab {
      padding: 6px 14px;
      border-radius: 9999px;
      font-size: 12px;
      font-weight: 600;
      background: rgba(255, 255, 255, 0.06);
      color: var(--text-secondary);
      border: 1px solid rgba(255, 255, 255, 0.08);
      cursor: pointer;
      white-space: nowrap;
      transition: all 0.2s ease;
    }
    .filter-tab.active {
      background: rgba(255, 255, 255, 0.16);
      color: #FFFFFF;
      border-color: rgba(255, 255, 255, 0.24);
    }

    /* Container for Session Cards */
    .container {
      display: flex;
      flex-direction: column;
      gap: 14px;
      flex: 1;
    }

    /* Session Card with Glassmorphism */
    .session-card {
      background: var(--card-bg);
      border: 1px solid var(--card-border);
      backdrop-filter: blur(var(--card-blur));
      -webkit-backdrop-filter: blur(var(--card-blur));
      border-radius: 22px;
      padding: 16px;
      display: flex;
      flex-direction: column;
      gap: 12px;
      transition: transform 0.25s var(--spring), box-shadow 0.25s ease, border-color 0.25s ease;
    }
    .session-card.waiting {
      border-color: rgba(255, 159, 10, 0.45);
      box-shadow: 0 0 35px rgba(255, 159, 10, 0.14);
      background: linear-gradient(180deg, rgba(255, 159, 10, 0.05) 0%, rgba(255, 255, 255, 0.02) 100%);
    }

    .card-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
    }
    .agent-header {
      display: flex;
      align-items: center;
      gap: 8px;
    }
    .agent-icon-badge {
      width: 28px;
      height: 28px;
      border-radius: 8px;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 13px;
      font-weight: 700;
    }
    .agent-icon-claude { background: rgba(217, 119, 6, 0.2); color: #F59E0B; border: 1px solid rgba(245, 158, 11, 0.3); }
    .agent-icon-antigravity { background: rgba(14, 165, 233, 0.2); color: #38BDF8; border: 1px solid rgba(56, 189, 248, 0.3); }
    .agent-icon-cursor { background: rgba(168, 85, 247, 0.2); color: #C084FC; border: 1px solid rgba(192, 132, 252, 0.3); }
    .agent-icon-codex { background: rgba(16, 185, 129, 0.2); color: #34D399; border: 1px solid rgba(52, 211, 153, 0.3); }

    .agent-title-col {
      display: flex;
      flex-direction: column;
    }
    .agent-name {
      font-size: 15px;
      font-weight: 700;
      letter-spacing: -0.2px;
      color: #FFFFFF;
    }
    .git-branch-tag {
      font-size: 11px;
      color: var(--text-secondary);
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    }

    .state-badge {
      font-size: 11px;
      font-weight: 700;
      padding: 3px 8px;
      border-radius: 9999px;
      text-transform: uppercase;
      letter-spacing: 0.5px;
    }
    .state-badge.working { background: rgba(10, 132, 255, 0.18); color: var(--apple-blue); border: 1px solid rgba(10, 132, 255, 0.3); }
    .state-badge.waiting { background: rgba(255, 159, 10, 0.22); color: var(--apple-orange); border: 1px solid rgba(255, 159, 10, 0.4); }
    .state-badge.done { background: rgba(52, 199, 89, 0.18); color: var(--apple-green); border: 1px solid rgba(52, 199, 89, 0.3); }
    .state-badge.idle { background: rgba(255, 255, 255, 0.08); color: var(--text-secondary); }

    .task-detail {
      font-size: 13.5px;
      color: rgba(255, 255, 255, 0.8);
      line-height: 1.45;
      word-break: break-word;
    }

    /* Pending Approval Box */
    .pending-box {
      background: rgba(0, 0, 0, 0.45);
      border: 1px solid rgba(255, 159, 10, 0.3);
      border-radius: 16px;
      padding: 14px;
      margin-top: 4px;
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .pending-title {
      font-size: 11px;
      font-weight: 700;
      color: var(--apple-orange);
      text-transform: uppercase;
      letter-spacing: 0.5px;
      display: flex;
      align-items: center;
      gap: 6px;
    }
    .pending-summary {
      font-size: 13px;
      color: #FFFFFF;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      word-break: break-all;
      background: rgba(255, 255, 255, 0.04);
      padding: 8px 10px;
      border-radius: 10px;
      border: 1px solid rgba(255, 255, 255, 0.06);
    }
    .pending-actions {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 10px;
    }
    .btn {
      appearance: none;
      border: none;
      padding: 12px 16px;
      border-radius: 12px;
      font-size: 14px;
      font-weight: 600;
      cursor: pointer;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      transition: transform 0.12s ease, opacity 0.12s ease;
    }
    .btn:active { transform: scale(0.96); }
    .btn-allow { background: var(--apple-green); color: #000000; font-weight: 700; }
    .btn-deny { background: rgba(255, 69, 58, 0.18); color: var(--apple-red); border: 1px solid rgba(255, 69, 58, 0.35); }
    .btn-chat-trigger {
      background: rgba(255, 255, 255, 0.08);
      color: #FFFFFF;
      border: 1px solid rgba(255, 255, 255, 0.12);
      padding: 10px 14px;
      border-radius: 14px;
      font-size: 13px;
      font-weight: 600;
      width: 100%;
      cursor: pointer;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      transition: background 0.2s ease;
    }
    .btn-chat-trigger:active { transform: scale(0.98); background: rgba(255, 255, 255, 0.14); }

    /* Empty state */
    .empty-state {
      text-align: center;
      color: var(--text-secondary);
      margin-top: 50px;
      font-size: 14px;
      line-height: 1.6;
      padding: 30px 20px;
      background: rgba(255, 255, 255, 0.02);
      border: 1px dashed rgba(255, 255, 255, 0.1);
      border-radius: 20px;
    }

    /* Apple AirDrop & Mobile Views */
    .mobile-view {
      display: none;
      flex-direction: column;
      flex: 1;
      padding-bottom: 95px;
      animation: viewSlide 0.32s cubic-bezier(0.16, 1, 0.3, 1) forwards;
    }
    .mobile-view.active {
      display: flex;
    }
    @keyframes viewSlide {
      from { opacity: 0; transform: translateY(10px) scale(0.99); }
      to { opacity: 1; transform: translateY(0) scale(1); }
    }

    /* Floating iOS 18 Glass Tab Bar */
    .ios-tab-bar {
      position: fixed;
      bottom: max(env(safe-area-inset-bottom), 14px);
      left: 18px;
      right: 18px;
      height: 64px;
      background: rgba(20, 20, 24, 0.85);
      backdrop-filter: blur(32px) saturate(190%);
      -webkit-backdrop-filter: blur(32px) saturate(190%);
      border: 1px solid rgba(255, 255, 255, 0.16);
      border-radius: 34px;
      display: flex;
      align-items: center;
      justify-content: space-around;
      padding: 0 10px;
      z-index: 90;
      box-shadow: 0 16px 44px rgba(0, 0, 0, 0.9), inset 0 1px 0 rgba(255, 255, 255, 0.18);
    }
    .ios-tab-item {
      position: relative;
      flex: 1;
      height: 100%;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 3px;
      color: rgba(255, 255, 255, 0.45);
      font-size: 11px;
      font-weight: 600;
      cursor: pointer;
      border: none;
      background: transparent;
      transition: color 0.2s ease, transform 0.15s ease;
      -webkit-tap-highlight-color: transparent;
    }
    .ios-tab-item:active { transform: scale(0.92); }
    .ios-tab-item.active { color: #FFFFFF; }
    .ios-tab-item.active .tab-icon-wrap {
      color: var(--apple-blue);
      transform: translateY(-1px);
    }
    .tab-icon-wrap {
      transition: transform 0.25s var(--spring), color 0.2s ease;
      display: flex;
      align-items: center;
      justify-content: center;
      position: relative;
    }
    .tab-badge {
      position: absolute;
      top: -3px;
      right: -8px;
      background: var(--apple-orange);
      color: #000000;
      font-size: 9px;
      font-weight: 800;
      padding: 1px 5px;
      border-radius: 9999px;
      box-shadow: 0 0 10px rgba(255, 159, 10, 0.7);
      display: none;
    }
    .tab-badge.show { display: block; }

    /* Apple Dynamic Island Floating Transfer Notification Toast */
    .airdrop-toast-banner {
      position: fixed;
      top: max(env(safe-area-inset-top, 14px), 14px);
      left: 50%;
      transform: translate(-50%, -130%) scale(0.9);
      width: calc(100% - 24px);
      max-width: 420px;
      background: rgba(18, 18, 22, 0.94);
      backdrop-filter: blur(36px) saturate(200%);
      -webkit-backdrop-filter: blur(36px) saturate(200%);
      border: 1px solid rgba(255, 255, 255, 0.18);
      border-radius: 28px;
      padding: 10px 14px;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      z-index: 9999;
      box-shadow: 0 20px 48px rgba(0, 0, 0, 0.8), 0 0 0 1px rgba(255, 255, 255, 0.08);
      opacity: 0;
      pointer-events: none;
      transition: transform 0.45s cubic-bezier(0.16, 1, 0.3, 1), opacity 0.3s ease;
    }
    .airdrop-toast-banner.show {
      transform: translate(-50%, 0) scale(1);
      opacity: 1;
      pointer-events: auto;
    }
    .airdrop-toast-icon-wrap {
      position: relative;
      width: 38px;
      height: 38px;
      border-radius: 50%;
      display: grid;
      place-items: center;
      flex-shrink: 0;
      color: #FFFFFF;
      background: linear-gradient(135deg, #0A84FF 0%, #5AC8FA 100%);
      box-shadow: 0 0 14px rgba(10, 132, 255, 0.5);
    }
    .airdrop-toast-icon-wrap.sent {
      background: linear-gradient(135deg, #34C759 0%, #30D5A0 100%);
      box-shadow: 0 0 14px rgba(52, 199, 89, 0.5);
    }
    .airdrop-toast-content {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
      gap: 2px;
    }
    .airdrop-toast-title {
      font-size: 13px;
      font-weight: 700;
      color: #FFFFFF;
      letter-spacing: -0.01em;
      display: flex;
      align-items: center;
      gap: 6px;
    }
    .airdrop-toast-tag {
      font-size: 9px;
      font-weight: 800;
      padding: 1px 6px;
      border-radius: 10px;
      background: rgba(255, 255, 255, 0.14);
      color: #FFFFFF;
      letter-spacing: 0.03em;
    }
    .airdrop-toast-desc {
      font-size: 12px;
      color: rgba(255, 255, 255, 0.7);
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .airdrop-toast-action {
      flex-shrink: 0;
      background: rgba(255, 255, 255, 0.16);
      border: none;
      color: #FFFFFF;
      font-size: 12px;
      font-weight: 600;
      padding: 7px 14px;
      border-radius: 20px;
      cursor: pointer;
      transition: background 0.15s ease, transform 0.12s ease;
      -webkit-tap-highlight-color: transparent;
    }
    .airdrop-toast-action:active {
      transform: scale(0.94);
      background: rgba(255, 255, 255, 0.28);
    }

    /* Apple AirDrop Hero Radar Card */
    .airdrop-hero-card {
      position: relative;
      background: linear-gradient(180deg, rgba(255, 255, 255, 0.07) 0%, rgba(255, 255, 255, 0.02) 100%);
      border: 1px solid rgba(255, 255, 255, 0.12);
      border-radius: 30px;
      padding: 32px 20px 24px;
      margin-bottom: 20px;
      backdrop-filter: blur(30px);
      -webkit-backdrop-filter: blur(30px);
      box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5), inset 0 1px 0 rgba(255, 255, 255, 0.15);
      display: flex;
      flex-direction: column;
      align-items: center;
      text-align: center;
      overflow: hidden;
    }
    .radar-emitter {
      position: relative;
      width: 140px;
      height: 140px;
      display: flex;
      align-items: center;
      justify-content: center;
      margin-bottom: 16px;
    }
    .radar-circle {
      position: absolute;
      border-radius: 50%;
      border: 1.5px solid rgba(10, 132, 255, 0.4);
      animation: airdropPulse 2.8s cubic-bezier(0.16, 1, 0.3, 1) infinite;
      pointer-events: none;
    }
    .radar-circle.r1 { width: 70px; height: 70px; }
    .radar-circle.r2 { width: 110px; height: 110px; animation-delay: 0.9s; }
    .radar-circle.r3 { width: 150px; height: 150px; animation-delay: 1.8s; }
    @keyframes airdropPulse {
      0% { transform: scale(0.85); opacity: 0.85; }
      100% { transform: scale(1.9); opacity: 0; }
    }
    .radar-center-node {
      position: relative;
      width: 60px;
      height: 60px;
      border-radius: 50%;
      background: radial-gradient(circle, rgba(10, 132, 255, 0.25) 0%, rgba(10, 132, 255, 0.08) 100%);
      border: 1.5px solid rgba(10, 132, 255, 0.45);
      color: var(--apple-blue);
      display: flex;
      align-items: center;
      justify-content: center;
      box-shadow: 0 0 25px rgba(10, 132, 255, 0.4);
      z-index: 2;
    }
    .radar-node-badge {
      position: absolute;
      bottom: 2px;
      right: 2px;
      width: 12px;
      height: 12px;
      border-radius: 50%;
      background: var(--apple-green);
      border: 2px solid #000000;
      box-shadow: 0 0 8px var(--apple-green);
    }
    .airdrop-hero-title {
      font-size: 18px;
      font-weight: 700;
      color: #FFFFFF;
      letter-spacing: -0.3px;
    }
    .airdrop-hero-sub {
      font-size: 12px;
      color: var(--text-secondary);
      margin-top: 3px;
      margin-bottom: 20px;
    }
    .btn-airdrop-main {
      appearance: none;
      border: none;
      background: linear-gradient(135deg, #0A84FF 0%, #0071E3 100%);
      color: #FFFFFF;
      font-weight: 700;
      font-size: 14.5px;
      padding: 14px 28px;
      border-radius: 9999px;
      cursor: pointer;
      display: flex;
      align-items: center;
      gap: 9px;
      box-shadow: 0 8px 24px rgba(10, 132, 255, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.25);
      transition: transform 0.15s ease, opacity 0.15s ease;
      width: 100%;
      max-width: 320px;
      justify-content: center;
    }
    .btn-airdrop-main:active { transform: scale(0.96); opacity: 0.9; }

    /* Progress Box with Shimmer */
    .airdrop-progress-box {
      width: 100%;
      margin-top: 18px;
      padding: 14px 16px;
      background: rgba(0, 0, 0, 0.6);
      border: 1px solid rgba(255, 255, 255, 0.12);
      border-radius: 18px;
    }
    .airdrop-prog-top {
      display: flex;
      justify-content: space-between;
      font-size: 12px;
      margin-bottom: 8px;
    }
    .airdrop-file-name {
      font-weight: 600;
      color: #FFFFFF;
      max-width: 180px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .airdrop-speed {
      color: var(--apple-green);
      font-family: ui-monospace, monospace;
      font-weight: 600;
    }
    .airdrop-bar-bg {
      width: 100%;
      height: 7px;
      background: rgba(255, 255, 255, 0.12);
      border-radius: 9999px;
      overflow: hidden;
    }
    .airdrop-bar-fill {
      width: 0%;
      height: 100%;
      background: linear-gradient(90deg, #0A84FF, #34C759, #0A84FF);
      background-size: 200% 100%;
      border-radius: 9999px;
      transition: width 0.15s linear;
      animation: airdropShimmer 2s linear infinite;
    }
    @keyframes airdropShimmer {
      0% { background-position: -200% 0; }
      100% { background-position: 200% 0; }
    }

    /* Transferred Files Tray */
    .airdrop-section-title {
      font-size: 12px;
      font-weight: 700;
      color: var(--text-secondary);
      text-transform: uppercase;
      letter-spacing: 0.05em;
      margin-bottom: 10px;
      padding-left: 4px;
    }
    .airdrop-files-tray {
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .airdrop-item {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 12px 14px;
      background: rgba(255, 255, 255, 0.04);
      border: 1px solid rgba(255, 255, 255, 0.08);
      border-radius: 18px;
      gap: 12px;
      backdrop-filter: blur(14px);
      -webkit-backdrop-filter: blur(14px);
    }
    .airdrop-item-left {
      display: flex;
      align-items: center;
      gap: 12px;
      min-width: 0;
    }
    .airdrop-item-icon {
      font-size: 20px;
      width: 38px;
      height: 38px;
      border-radius: 12px;
      background: rgba(255, 255, 255, 0.08);
      display: flex;
      align-items: center;
      justify-content: center;
      flex-shrink: 0;
    }
    .airdrop-item-meta {
      display: flex;
      flex-direction: column;
      min-width: 0;
    }
    .airdrop-item-name {
      font-size: 13px;
      font-weight: 600;
      color: #FFFFFF;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .airdrop-item-sub {
      font-size: 11px;
      color: var(--text-secondary);
      margin-top: 1px;
    }
    .airdrop-item-actions {
      display: flex;
      gap: 6px;
      flex-shrink: 0;
    }
    .btn-item-action {
      appearance: none;
      border: none;
      padding: 6px 12px;
      border-radius: 10px;
      font-size: 11.5px;
      font-weight: 600;
      cursor: pointer;
      background: rgba(255, 255, 255, 0.1);
      color: #FFFFFF;
      text-decoration: none;
    }
    .btn-item-action:active { transform: scale(0.96); }
    .btn-item-action.primary { background: var(--apple-blue); }
    .empty-tray {
      text-align: center;
      color: var(--text-secondary);
      font-size: 13px;
      line-height: 1.5;
      padding: 28px 16px;
      background: rgba(255, 255, 255, 0.02);
      border: 1px dashed rgba(255, 255, 255, 0.08);
      border-radius: 20px;
    }

    /* Device View Cards */
    .device-card {
      background: rgba(255, 255, 255, 0.05);
      border: 1px solid rgba(255, 255, 255, 0.1);
      border-radius: 26px;
      padding: 20px;
      margin-bottom: 16px;
    }
    .device-card-header {
      display: flex;
      align-items: center;
      gap: 12px;
      padding-bottom: 16px;
      border-bottom: 1px solid rgba(255, 255, 255, 0.08);
      margin-bottom: 14px;
    }
    .device-avatar {
      font-size: 26px;
      width: 44px;
      height: 44px;
      border-radius: 14px;
      background: rgba(255, 255, 255, 0.08);
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .device-name {
      font-size: 15px;
      font-weight: 700;
      color: #FFFFFF;
    }
    .device-sub {
      font-size: 11.5px;
      color: var(--text-secondary);
    }
    .device-pill {
      margin-left: auto;
      font-size: 10px;
      font-weight: 700;
      padding: 3px 8px;
      border-radius: 9999px;
      background: rgba(52, 199, 89, 0.18);
      color: var(--apple-green);
      border: 1px solid rgba(52, 199, 89, 0.3);
    }
    .device-info-list {
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .device-info-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      font-size: 12.5px;
      color: var(--text-secondary);
    }
    .device-info-row strong {
      color: #FFFFFF;
      font-weight: 600;
    }

    /* Media Preview Modal */
    .media-modal-backdrop {
      position: fixed;
      inset: 0;
      background: rgba(0, 0, 0, 0.88);
      backdrop-filter: blur(24px);
      -webkit-backdrop-filter: blur(24px);
      z-index: 200;
      display: flex;
      align-items: center;
      justify-content: center;
      padding: 20px;
    }
    .media-modal-card {
      background: #18181A;
      border: 1px solid rgba(255, 255, 255, 0.16);
      border-radius: 24px;
      width: 100%;
      max-width: 480px;
      max-height: 85vh;
      display: flex;
      flex-direction: column;
      overflow: hidden;
      box-shadow: 0 20px 60px rgba(0, 0, 0, 0.9);
    }
    .media-modal-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 14px 18px;
      border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    }
    .media-modal-title {
      font-size: 14px;
      font-weight: 600;
      color: #FFFFFF;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .media-modal-close {
      appearance: none;
      border: none;
      background: rgba(255, 255, 255, 0.1);
      color: #FFFFFF;
      width: 28px;
      height: 28px;
      border-radius: 50%;
      cursor: pointer;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 13px;
    }
    .media-modal-body {
      flex: 1;
      display: flex;
      align-items: center;
      justify-content: center;
      background: #000000;
      overflow: hidden;
      min-height: 240px;
    }
    .media-modal-body img, .media-modal-body video {
      max-width: 100%;
      max-height: 60vh;
      object-fit: contain;
    }
    .media-modal-footer {
      display: flex;
      gap: 10px;
      padding: 14px 18px;
      border-top: 1px solid rgba(255, 255, 255, 0.08);
      background: #141416;
    }
    .media-btn-download {
      flex: 1;
      text-align: center;
      padding: 10px;
      border-radius: 12px;
      background: var(--apple-blue);
      color: #FFFFFF;
      font-weight: 600;
      font-size: 13px;
      text-decoration: none;
    }
    .media-btn-share {
      appearance: none;
      border: 1px solid rgba(255, 255, 255, 0.14);
      background: rgba(255, 255, 255, 0.08);
      color: #FFFFFF;
      padding: 10px 18px;
      border-radius: 12px;
      font-weight: 600;
      font-size: 13px;
      cursor: pointer;
    }

    /* Full Agent Chat Bottom Sheet Drawer */
    .chat-backdrop {
      position: fixed;
      inset: 0;
      background: rgba(0, 0, 0, 0.72);
      backdrop-filter: blur(14px);
      -webkit-backdrop-filter: blur(14px);
      z-index: 100;
      opacity: 0;
      pointer-events: none;
      transition: opacity 0.3s ease;
    }
    .chat-backdrop.open {
      opacity: 1;
      pointer-events: auto;
    }
    .chat-drawer {
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      height: 90vh;
      max-height: 850px;
      background: #101012;
      border-top: 1px solid rgba(255, 255, 255, 0.18);
      border-radius: 28px 28px 0 0;
      z-index: 110;
      transform: translateY(100%);
      transition: transform 0.4s var(--spring);
      display: flex;
      flex-direction: column;
      overflow: hidden;
      box-shadow: 0 -12px 40px rgba(0, 0, 0, 0.9);
    }
    .chat-drawer.open {
      transform: translateY(0);
    }
    .drawer-handle {
      width: 36px;
      height: 4px;
      border-radius: 2px;
      background: rgba(255, 255, 255, 0.28);
      margin: 10px auto 4px;
    }
    .drawer-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 10px 18px 14px;
      border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    }
    .drawer-header-left {
      display: flex;
      align-items: center;
      gap: 10px;
    }
    .drawer-title {
      font-size: 16px;
      font-weight: 700;
      color: #FFFFFF;
      letter-spacing: -0.3px;
    }
    .drawer-subtitle {
      font-size: 11.5px;
      color: var(--apple-green);
      display: flex;
      align-items: center;
      gap: 4px;
    }
    .btn-close-drawer {
      width: 30px;
      height: 30px;
      border-radius: 50%;
      background: rgba(255, 255, 255, 0.1);
      border: none;
      color: #FFFFFF;
      font-size: 16px;
      cursor: pointer;
      display: flex;
      align-items: center;
      justify-content: center;
    }

    /* Chat Messages Stream */
    .chat-messages {
      flex: 1;
      overflow-y: auto;
      padding: 16px;
      display: flex;
      flex-direction: column;
      gap: 12px;
      scroll-behavior: smooth;
    }
    .chat-bubble {
      max-width: 86%;
      padding: 12px 16px;
      font-size: 14px;
      line-height: 1.45;
      word-break: break-word;
    }
    .chat-bubble.user {
      align-self: flex-end;
      background: var(--apple-blue);
      color: #FFFFFF;
      border-radius: 20px 20px 4px 20px;
      box-shadow: 0 4px 16px rgba(10, 132, 255, 0.3);
    }
    .chat-bubble.assistant {
      align-self: flex-start;
      background: rgba(255, 255, 255, 0.07);
      border: 1px solid rgba(255, 255, 255, 0.1);
      color: #F4F4F6;
      border-radius: 20px 20px 20px 4px;
    }
    .chat-bubble.tool {
      align-self: flex-start;
      background: rgba(0, 0, 0, 0.5);
      border: 1px dashed rgba(255, 255, 255, 0.15);
      color: rgba(255, 255, 255, 0.7);
      border-radius: 12px;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 12px;
      padding: 8px 12px;
    }
    .chat-time {
      font-size: 10px;
      opacity: 0.5;
      margin-top: 4px;
      display: block;
      text-align: right;
    }

    /* Suggestion Chips */
    .suggestion-chips {
      display: flex;
      gap: 6px;
      padding: 8px 16px;
      overflow-x: auto;
      scrollbar-width: none;
      border-top: 1px solid rgba(255, 255, 255, 0.05);
    }
    .suggestion-chips::-webkit-scrollbar { display: none; }
    .chip {
      background: rgba(255, 255, 255, 0.08);
      border: 1px solid rgba(255, 255, 255, 0.12);
      border-radius: 9999px;
      padding: 5px 12px;
      font-size: 12px;
      color: rgba(255, 255, 255, 0.85);
      white-space: nowrap;
      cursor: pointer;
    }
    .chip:active { background: rgba(255, 255, 255, 0.18); }

    /* Chat Input Area */
    .chat-input-bar {
      padding: 10px 16px max(env(safe-area-inset-bottom), 14px);
      background: #0B0B0D;
      border-top: 1px solid rgba(255, 255, 255, 0.1);
      display: flex;
      align-items: center;
      gap: 10px;
    }
    .chat-input {
      flex: 1;
      background: rgba(255, 255, 255, 0.08);
      border: 1px solid rgba(255, 255, 255, 0.14);
      border-radius: 20px;
      color: #FFFFFF;
      padding: 10px 16px;
      font-size: 14.5px;
      outline: none;
      font-family: inherit;
    }
    .btn-send-msg {
      width: 38px;
      height: 38px;
      border-radius: 50%;
      background: var(--apple-blue);
      border: none;
      color: #FFFFFF;
      display: flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      shrink: 0;
    }
    .btn-send-msg:active { transform: scale(0.92); }

    /* iOS Install Modal */
    .ios-modal {
      display: none;
      position: fixed;
      inset: 0;
      background: rgba(0,0,0,0.7);
      backdrop-filter: blur(14px);
      z-index: 150;
      align-items: flex-end;
    }
    .ios-modal.open { display: flex; }
    .ios-modal-sheet {
      background: #1C1C1E;
      border-top: 1px solid rgba(255,255,255,0.15);
      border-radius: 24px 24px 0 0;
      padding: 24px 20px max(env(safe-area-inset-bottom), 24px);
      width: 100%;
      color: #FFFFFF;
    }
    .ios-step {
      display: flex;
      align-items: center;
      gap: 12px;
      margin-top: 14px;
      font-size: 14px;
      color: rgba(255,255,255,0.85);
    }
  </style>
</head>
<body>
  <div class="ambient-glow" id="ambientGlow"></div>

  <!-- Apple Dynamic Island Floating Transfer Notification Toast -->
  <div class="airdrop-toast-banner" id="airdropToastBanner">
    <div class="airdrop-toast-icon-wrap" id="airdropToastIcon">
      <svg viewBox="0 0 24 24" width="20" height="20" stroke="currentColor" fill="none" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
        <polyline points="7 10 12 15 17 10"/>
        <line x1="12" y1="15" x2="12" y2="3"/>
      </svg>
    </div>
    <div class="airdrop-toast-content">
      <div class="airdrop-toast-title">
        <span id="airdropToastTitle">Received from Windows PC</span>
        <span class="airdrop-toast-tag" id="airdropToastTag">AIRDROP</span>
      </div>
      <div class="airdrop-toast-desc" id="airdropToastDesc">Document.pdf • 2.4 MB</div>
    </div>
    <button type="button" class="airdrop-toast-action" id="airdropToastAction" onclick="hideAirDropToast()">
      View
    </button>
  </div>

  <!-- Top Apple Dynamic Island -->
  <header>
    <div class="dynamic-island" id="dynamicIsland" onclick="toggleIsland(event)">
      <!-- Compact Island View -->
      <div class="island-compact-row">
        <div class="island-left">
          <div class="companion-avatar">
            <svg viewBox="0 0 32 32" width="24" height="24">
              <circle cx="16" cy="16" r="14" fill="#1C1C1E" stroke="rgba(255,255,255,0.22)" stroke-width="1.5"/>
              <ellipse cx="11.5" cy="14" rx="2" ry="3.2" fill="#38BDF8" class="blinking-eye"/>
              <ellipse cx="20.5" cy="14" rx="2" ry="3.2" fill="#38BDF8" class="blinking-eye"/>
              <path d="M 12 20 Q 16 23.5 20 20" stroke="#ffffff" stroke-width="1.6" fill="none" stroke-linecap="round"/>
            </svg>
          </div>
          <span class="island-label" id="islandLabel">Notch Remote</span>
        </div>
        <div class="island-right">
          <div class="waveform" id="waveform">
            <span class="eq-bar"></span>
            <span class="eq-bar"></span>
            <span class="eq-bar"></span>
            <span class="eq-bar"></span>
          </div>
          <span class="pulse-dot" id="islandDot"></span>
        </div>
      </div>

      <!-- Expanded Island View -->
      <div class="island-expanded-view">
        <div class="exp-top">
          <div class="exp-left">
            <div class="companion-avatar" style="width: 38px; height: 38px;">
              <svg viewBox="0 0 32 32" width="38" height="38">
                <circle cx="16" cy="16" r="15" fill="#242428" stroke="rgba(255,255,255,0.25)" stroke-width="1.5"/>
                <ellipse cx="11" cy="14" rx="2.5" ry="3.8" fill="#38BDF8" class="blinking-eye"/>
                <ellipse cx="21" cy="14" rx="2.5" ry="3.8" fill="#38BDF8" class="blinking-eye"/>
                <path d="M 11.5 21 Q 16 25.5 20.5 21" stroke="#ffffff" stroke-width="2" fill="none" stroke-linecap="round"/>
              </svg>
            </div>
            <div>
              <div class="exp-title" id="expTitle">Notch Remote</div>
              <div class="exp-sub" id="expSub">Connected to PC via LAN</div>
            </div>
          </div>
          <span class="exp-pill" id="expPill">ONLINE</span>
        </div>
        <div class="exp-actions">
          <button class="exp-btn exp-btn-chat" onclick="openTopChat(event)">
            💬 Open Agent Chat
          </button>
          <button class="exp-btn exp-btn-close" onclick="collapseIsland(event)">
            ✕ Collapse
          </button>
        </div>
      </div>
    </div>
  </header>

  <!-- View 1: Apple AirDrop View (Active by default) -->
  <section class="mobile-view active" id="view-airdrop">
    <div class="airdrop-hero-card">
      <div class="radar-emitter">
        <div class="radar-circle r1"></div>
        <div class="radar-circle r2"></div>
        <div class="radar-circle r3"></div>
        <div class="radar-center-node">
          <svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
            <rect width="20" height="14" x="2" y="3" rx="2" />
            <line x1="8" x2="16" y1="21" y2="21" />
            <line x1="12" x2="12" y1="17" y2="21" />
          </svg>
          <span class="radar-node-badge"></span>
        </div>
      </div>
      <div class="airdrop-hero-title">PC Workstation</div>
      <div class="airdrop-hero-sub">Apple AirDrop · Wi-Fi Direct Stream · 0 Limits</div>

      <button class="btn-airdrop-main" onclick="document.getElementById('airdropFileInput').click()">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242" />
          <path d="M12 12v9" />
          <path d="m8 17 4-4 4 4" />
        </svg>
        <span>Send Photos, 4K Videos or Files</span>
      </button>
      <input type="file" id="airdropFileInput" multiple style="display:none" onchange="handleAirDropSelected(this.files)" />

      <button class="btn-airdrop-main" style="margin-top:10px;" onclick="document.getElementById('airdropFolderInput').click()">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
        </svg>
        <span>Send a Folder</span>
      </button>
      <input type="file" id="airdropFolderInput" webkitdirectory directory multiple style="display:none" onchange="handleFolderSelected(this.files)" />
      <div style="margin-top:8px;font-size:11px;opacity:.6;text-align:center;">Folders keep their structure · up to 10 GB per transfer · you can also drop a folder here on a computer</div>

      <!-- Active Streaming Progress -->
      <div class="airdrop-progress-box" id="airdropProgressBox" style="display: none;">
        <div class="airdrop-prog-top">
          <span class="airdrop-file-name" id="airdropProgName">Uploading file…</span>
          <span class="airdrop-speed" id="airdropProgSpeed">0% • 0 MB/s</span>
        </div>
        <div class="airdrop-bar-bg">
          <div class="airdrop-bar-fill" id="airdropBarFill"></div>
        </div>
      </div>
    </div>

    <!-- Transferred Files Tray -->
    <div class="airdrop-section-title">Transferred Files (<span id="trayCount">0</span>)</div>
    <div class="airdrop-files-tray" id="airdropFilesTray">
      <div class="empty-tray">No files transferred yet.<br>Tap above to AirDrop photos or videos to PC!</div>
    </div>
  </section>

  <!-- View 2: Agents & Live Sessions -->
  <section class="mobile-view" id="view-agents">
    <!-- Filter Tabs -->
    <div class="filter-tabs">
      <button class="filter-tab active" onclick="setFilter('all', this)">All Agents (<span id="countAll">0</span>)</button>
      <button class="filter-tab" onclick="setFilter('active', this)">Active (<span id="countActive">0</span>)</button>
      <button class="filter-tab" onclick="setFilter('waiting', this)">Needs Approval (<span id="countWaiting">0</span>)</button>
    </div>

    <!-- Agent Sessions List -->
    <main class="container" id="sessions">
      <div class="empty-state">Connecting to Blobi on your PC…</div>
    </main>
  </section>

  <!-- View 3: Device & Pairing -->
  <section class="mobile-view" id="view-device">
    <div class="device-card">
      <div class="device-card-header">
        <div class="device-avatar">🖥️</div>
        <div>
          <div class="device-name">PC Workstation Bridge</div>
          <div class="device-sub" id="deviceIpLabel">Direct Local Wi-Fi</div>
        </div>
        <span class="device-pill">ONLINE</span>
      </div>
      <div class="device-info-list">
        <div class="device-info-row">
          <span>Bridge Protocol</span>
          <strong>SSE & HTTP/2 Stream</strong>
        </div>
        <div class="device-info-row">
          <span>AirDrop Buffer</span>
          <strong>Direct Disk Pipe (up to 10 GB)</strong>
        </div>
        <div class="device-info-row">
          <span>Security Handshake</span>
          <strong>Token Authenticated</strong>
        </div>
      </div>
    </div>

    <!-- PWA Install Standalone App Banner -->
    <div class="install-banner" id="installBanner" style="display: none;">
      <div class="install-banner-left">
        <span class="install-banner-icon">📲</span>
        <div class="install-banner-text">
          <span class="install-banner-title">Install Notch Remote</span>
          <span class="install-banner-desc">Add to Home Screen / WebAPK for native feel</span>
        </div>
      </div>
      <button class="btn-install" onclick="promptInstall(event)">Install</button>
    </div>
  </section>

  <!-- Floating iOS 18 Tab Bar -->
  <nav class="ios-tab-bar">
    <button class="ios-tab-item active" data-tab="airdrop" onclick="switchMobileTab('airdrop')">
      <div class="tab-icon-wrap">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242" />
          <path d="M12 12v9" />
          <path d="m8 17 4-4 4 4" />
        </svg>
      </div>
      <span>AirDrop</span>
    </button>
    <button class="ios-tab-item" data-tab="agents" onclick="switchMobileTab('agents')">
      <div class="tab-icon-wrap">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="11" width="18" height="10" rx="3" />
          <circle cx="12" cy="5" r="2" />
          <path d="M12 7v4" />
          <line x1="8" y1="16" x2="8" y2="16.01" />
          <line x1="16" y1="16" x2="16" y2="16.01" />
        </svg>
        <span class="tab-badge" id="agentBadge">!</span>
      </div>
      <span>Agents</span>
    </button>
    <button class="ios-tab-item" data-tab="device" onclick="switchMobileTab('device')">
      <div class="tab-icon-wrap">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
          <rect width="14" height="20" x="5" y="2" rx="2" ry="2" />
          <path d="M12 18h.01" />
        </svg>
      </div>
      <span>Device</span>
    </button>
  </nav>

  <!-- Chat Drawer Sheet -->
  <div class="chat-backdrop" id="chatBackdrop" onclick="closeChat()"></div>
  <div class="chat-drawer" id="chatDrawer">
    <div class="drawer-handle" onclick="closeChat()"></div>
    <div class="drawer-header">
      <div class="drawer-header-left">
        <div class="companion-avatar" style="width: 28px; height: 28px;">
          <svg viewBox="0 0 32 32" width="28" height="28">
            <circle cx="16" cy="16" r="14" fill="#1C1C1E" stroke="rgba(255,255,255,0.2)" stroke-width="1.5"/>
            <ellipse cx="11.5" cy="14" rx="2" ry="3" fill="#38BDF8"/>
            <ellipse cx="20.5" cy="14" rx="2" ry="3" fill="#38BDF8"/>
            <path d="M 12 20 Q 16 23 20 20" stroke="#ffffff" stroke-width="1.5" fill="none" stroke-linecap="round"/>
          </svg>
        </div>
        <div>
          <div class="drawer-title" id="chatAgentName">Agent Chat</div>
          <div class="drawer-subtitle">
            <span class="pulse-dot" style="width: 6px; height: 6px;"></span>
            <span>Live Bidirectional Bridge</span>
          </div>
        </div>
      </div>
      <button class="btn-close-drawer" onclick="closeChat()">✕</button>
    </div>

    <div class="chat-messages" id="chatMessages">
      <div class="empty-state" style="margin-top: 20px;">Loading transcript…</div>
    </div>

    <!-- Quick Suggestion Chips -->
    <div class="suggestion-chips">
      <span class="chip" onclick="quickSend('Yes, proceed with the changes')">Proceed</span>
      <span class="chip" onclick="quickSend('Run npm test to verify')">Run tests</span>
      <span class="chip" onclick="quickSend('Check and fix all errors')">Fix errors</span>
      <span class="chip" onclick="quickSend('Give me an update on current progress')">Status update</span>
    </div>

    <!-- Message Input Bar -->
    <div class="chat-input-bar">
      <input type="text" class="chat-input" id="chatInput" placeholder="Message agent…" onkeydown="if(event.key==='Enter') sendChatMessage()" />
      <button class="btn-send-msg" onclick="sendChatMessage()">
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
          <line x1="12" y1="19" x2="12" y2="5"></line>
          <polyline points="5 12 12 5 19 12"></polyline>
        </svg>
      </button>
    </div>
  </div>

  <!-- iOS Add to Home Screen Modal -->
  <div class="ios-modal" id="iosModal" onclick="closeIosModal(event)">
    <div class="ios-modal-sheet" onclick="event.stopPropagation()">
      <h3 style="font-size: 17px; font-weight: 700; margin-bottom: 6px;">Install Notch on iOS</h3>
      <p style="font-size: 13px; color: var(--text-secondary);">Run Notch Remote as a native fullscreen app directly on your iPhone:</p>
      <div class="ios-step">
        <span style="font-size: 20px;">1️⃣</span>
        <span>Tap the <strong>Share</strong> button (box with upward arrow) in Safari.</span>
      </div>
      <div class="ios-step">
        <span style="font-size: 20px;">2️⃣</span>
        <span>Scroll down and tap <strong>Add to Home Screen ⊞</strong>.</span>
      </div>
      <button class="btn btn-allow" style="width: 100%; margin-top: 18px;" onclick="closeIosModal()">Got It</button>
    </div>
  </div>

  <!-- Media Preview Modal -->
  <div class="media-modal-backdrop" id="mediaModalBackdrop" style="display: none;" onclick="closeMediaModal(event)">
    <div class="media-modal-card" onclick="event.stopPropagation()">
      <div class="media-modal-header">
        <span class="media-modal-title" id="mediaModalTitle">File Preview</span>
        <button class="media-modal-close" onclick="closeMediaModal()">✕</button>
      </div>
      <div class="media-modal-body" id="mediaModalBody"></div>
      <div class="media-modal-footer">
        <a class="media-btn-download" id="mediaDownloadBtn" href="#" download>Download to Phone</a>
        <button class="media-btn-share" id="mediaShareBtn" onclick="shareCurrentMedia()">Share ↗</button>
      </div>
    </div>
  </div>

  <script>
    const serverToken = '${serverToken}';
    // Persist token in localStorage
    localStorage.setItem('notch_remote_token', serverToken);

    let activeAgents = [];
    let currentFilter = 'all';
    let currentChatSessionId = null;
    let deferredInstallPrompt = null;
    let chatRefreshTimer = null;
    let localTransfers = [];
    let currentPreviewTransfer = null;

    // Service Worker Registration for PWA & WebAPK
    if ('serviceWorker' in navigator) {
      window.addEventListener('load', () => {
        navigator.serviceWorker.register('/sw.js?token=' + encodeURIComponent(serverToken)).catch(() => {});
      });
    }

    // Android PWA install trigger
    window.addEventListener('beforeinstallprompt', (e) => {
      e.preventDefault();
      deferredInstallPrompt = e;
      const banner = document.getElementById('installBanner');
      if (banner && !window.matchMedia('(display-mode: standalone)').matches) {
        banner.style.display = 'flex';
      }
    });

    const isIos = /iphone|ipad|ipod/.test(window.navigator.userAgent.toLowerCase());
    if (isIos && !window.navigator.standalone && !window.matchMedia('(display-mode: standalone)').matches) {
      const banner = document.getElementById('installBanner');
      if (banner) banner.style.display = 'flex';
    }

    function promptInstall(e) {
      if (e) e.stopPropagation();
      if (deferredInstallPrompt) {
        deferredInstallPrompt.prompt();
        deferredInstallPrompt.userChoice.then(() => {
          deferredInstallPrompt = null;
          document.getElementById('installBanner').style.display = 'none';
        });
      } else if (isIos) {
        document.getElementById('iosModal').classList.add('open');
      } else {
        alert('To install on your phone: Tap your browser menu (⋮ or Share) and select "Add to Home Screen" or "Install App".');
      }
    }

    function closeIosModal() {
      document.getElementById('iosModal').classList.remove('open');
    }

    // Dynamic Island Interaction
    function toggleIsland(e) {
      if (e) e.stopPropagation();
      const island = document.getElementById('dynamicIsland');
      island.classList.toggle('expanded');
      if (navigator.vibrate) navigator.vibrate([15]);
    }

    function collapseIsland(e) {
      if (e) e.stopPropagation();
      document.getElementById('dynamicIsland').classList.remove('expanded');
    }

    function openTopChat(e) {
      if (e) e.stopPropagation();
      collapseIsland();
      if (activeAgents.length > 0) {
        openChat(activeAgents[0].id);
      }
    }

    function setFilter(filter, el) {
      currentFilter = filter;
      document.querySelectorAll('.filter-tab').forEach(t => t.classList.remove('active'));
      if (el) el.classList.add('active');
      renderSessions();
      if (navigator.vibrate) navigator.vibrate([10]);
    }

    function updateDynamicIslandState(agents) {
      const island = document.getElementById('dynamicIsland');
      const glow = document.getElementById('ambientGlow');
      const label = document.getElementById('islandLabel');
      const dot = document.getElementById('islandDot');
      const expTitle = document.getElementById('expTitle');
      const expSub = document.getElementById('expSub');
      const expPill = document.getElementById('expPill');

      island.className = 'dynamic-island' + (island.classList.contains('expanded') ? ' expanded' : '');
      glow.className = 'ambient-glow';
      dot.className = 'pulse-dot';
      const deviceIp = document.getElementById('deviceIpLabel');
      if (deviceIp) deviceIp.innerText = location.host;

      if (!agents || agents.length === 0) {
        island.classList.add('idle');
        glow.classList.add('idle');
        dot.classList.add('idle');
        label.innerText = 'Notch Remote';
        expTitle.innerText = 'Notch Remote';
        expSub.innerText = 'No active coding agents on PC';
        expPill.innerText = 'IDLE';
        expPill.style.background = 'rgba(255,255,255,0.12)';
        expPill.style.color = '#FFFFFF';
        return;
      }

      const waitingAgent = agents.find(a => a.state === 'waiting');
      const workingAgent = agents.find(a => a.state === 'working');
      const topAgent = waitingAgent || workingAgent || agents[0];

      if (waitingAgent) {
        island.classList.add('waiting');
        glow.classList.add('waiting');
        dot.classList.add('waiting');
        label.innerText = (topAgent.name || 'Agent') + ' · Needs Approval';
        expTitle.innerText = topAgent.name + ' Needs Approval';
        expSub.innerText = topAgent.pending ? (topAgent.pending.summary || 'Approval required') : 'Waiting on input';
        expPill.innerText = 'APPROVAL';
        expPill.style.background = 'rgba(255,159,10,0.2)';
        expPill.style.color = '#FF9F0A';
      } else if (workingAgent) {
        island.classList.add('working');
        glow.classList.add('working');
        dot.classList.add('working');
        label.innerText = (topAgent.name || 'Agent') + ' · Working';
        expTitle.innerText = topAgent.name;
        expSub.innerText = topAgent.detail || topAgent.title || 'Running tasks…';
        expPill.innerText = 'WORKING';
        expPill.style.background = 'rgba(10,132,255,0.2)';
        expPill.style.color = '#0A84FF';
      } else {
        island.classList.add('done');
        glow.classList.add('done');
        dot.classList.add('done');
        label.innerText = topAgent.name + ' · Ready';
        expTitle.innerText = topAgent.name;
        expSub.innerText = topAgent.title || 'Session complete';
        expPill.innerText = 'READY';
        expPill.style.background = 'rgba(52,199,89,0.2)';
        expPill.style.color = '#34C759';
      }
    }

    function renderSessions() {
      const container = document.getElementById('sessions');
      const countAll = document.getElementById('countAll');
      const countActive = document.getElementById('countActive');
      const countWaiting = document.getElementById('countWaiting');

      const all = activeAgents || [];
      const active = all.filter(a => a.state === 'working');
      const waiting = all.filter(a => a.state === 'waiting');

      const badge = document.getElementById('agentBadge');
      if (badge) {
        if (waiting.length > 0) {
          badge.classList.add('show');
          badge.innerText = waiting.length;
        } else {
          badge.classList.remove('show');
        }
      }

      if (countAll) countAll.innerText = all.length;
      if (countActive) countActive.innerText = active.length;
      if (countWaiting) countWaiting.innerText = waiting.length;

      let filtered = all;
      if (currentFilter === 'active') filtered = active;
      if (currentFilter === 'waiting') filtered = waiting;

      if (filtered.length === 0) {
        container.innerHTML = '<div class="empty-state">No agents currently in this view.<br><br>Start Antigravity, Claude Code, or Cursor on PC to interact with them here.</div>';
        return;
      }

      container.innerHTML = filtered.map(agent => {
        const isWaiting = agent.state === 'waiting' && agent.pending;
        const pending = agent.pending;
        const sourceClass = 'agent-icon-' + (agent.source || 'claude');
        const sourceChar = (agent.source || 'C').charAt(0).toUpperCase();

        return \`
          <div class="session-card \${isWaiting ? 'waiting' : ''}" id="card-\${agent.id}">
            <div class="card-top">
              <div class="agent-header">
                <div class="agent-icon-badge \${sourceClass}">\${sourceChar}</div>
                <div class="agent-title-col">
                  <span class="agent-name">\${agent.name}</span>
                  \${agent.git ? \`<span class="git-branch-tag">⎇ \${agent.git.branch || 'main'} (\${agent.git.changed || 0} changes)</span>\` : ''}
                </div>
              </div>
              <span class="state-badge \${agent.state}">\${agent.state}</span>
            </div>

            <div class="task-detail">\${agent.detail || agent.title || 'Running session…'}</div>

            \${isWaiting ? \`
              <div class="pending-box">
                <div class="pending-title">
                  <span>⚠️ Action Required: \${pending.tool || 'Terminal / Git'}</span>
                </div>
                <div class="pending-summary">\${pending.summary || 'Approve execution?'}</div>
                <div class="pending-actions">
                  <button class="btn btn-deny" onclick="sendDecision('\${agent.id}', 'deny')">Deny</button>
                  <button class="btn btn-allow" onclick="sendDecision('\${agent.id}', 'allow')">Allow</button>
                </div>
              </div>
            \` : ''}

            <button class="btn-chat-trigger" onclick="openChat('\${agent.id}')">
              <span>💬 Open Live Session Chat</span>
            </button>
          </div>
        \`;
      }).join('');
    }

    async function sendDecision(sessionId, decision) {
      if (navigator.vibrate) navigator.vibrate([20]);
      try {
        await fetch('/api/decision?token=' + encodeURIComponent(serverToken), {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ sessionId, decision })
        });
      } catch (err) {
        alert('Failed to send decision: ' + err.message);
      }
    }

    // Agent Chat Drawer Implementation
    function openChat(sessionId) {
      currentChatSessionId = sessionId;
      const agent = activeAgents.find(a => a.id === sessionId);
      document.getElementById('chatAgentName').innerText = (agent ? agent.name : 'Agent') + ' Chat';
      document.getElementById('chatBackdrop').classList.add('open');
      document.getElementById('chatDrawer').classList.add('open');
      document.getElementById('chatInput').focus();
      if (navigator.vibrate) navigator.vibrate([15]);

      loadTranscript();
      if (chatRefreshTimer) clearInterval(chatRefreshTimer);
      chatRefreshTimer = setInterval(loadTranscript, 2500);
    }

    function closeChat() {
      document.getElementById('chatBackdrop').classList.remove('open');
      document.getElementById('chatDrawer').classList.remove('open');
      currentChatSessionId = null;
      if (chatRefreshTimer) {
        clearInterval(chatRefreshTimer);
        chatRefreshTimer = null;
      }
    }

    async function loadTranscript() {
      if (!currentChatSessionId) return;
      try {
        const res = await fetch('/api/transcript?token=' + encodeURIComponent(serverToken) + '&sessionId=' + encodeURIComponent(currentChatSessionId));
        if (!res.ok) return;
        const data = await res.json();
        renderTranscript(data.transcript || []);
      } catch (e) {}
    }

    function renderTranscript(messages) {
      const container = document.getElementById('chatMessages');
      if (!messages || messages.length === 0) {
        container.innerHTML = '<div class="empty-state">No messages recorded in this session yet.<br>Send a prompt below to interact with the agent!</div>';
        return;
      }

      container.innerHTML = messages.map(msg => {
        const role = msg.role || 'assistant';
        const dateStr = msg.timestamp ? new Date(msg.timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '';
        return \`
          <div class="chat-bubble \${role}">
            <div>\${escapeHtml(msg.text)}</div>
            \${dateStr ? \`<span class="chat-time">\${dateStr}</span>\` : ''}
          </div>
        \`;
      }).join('');
      container.scrollTop = container.scrollHeight;
    }

    function escapeHtml(text) {
      const div = document.createElement('div');
      div.innerText = text;
      return div.innerHTML;
    }

    async function quickSend(text) {
      const input = document.getElementById('chatInput');
      input.value = text;
      await sendChatMessage();
    }

    async function sendChatMessage() {
      const input = document.getElementById('chatInput');
      const text = input.value.trim();
      if (!text || !currentChatSessionId) return;
      input.value = '';
      if (navigator.vibrate) navigator.vibrate([15]);

      // Optimistic render
      const container = document.getElementById('chatMessages');
      const optimisticDiv = document.createElement('div');
      optimisticDiv.className = 'chat-bubble user';
      optimisticDiv.innerHTML = '<div>' + escapeHtml(text) + '</div><span class="chat-time">Just now</span>';
      container.appendChild(optimisticDiv);
      container.scrollTop = container.scrollHeight;

      try {
        await fetch('/api/message?token=' + encodeURIComponent(serverToken), {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ sessionId: currentChatSessionId, text })
        });
        setTimeout(loadTranscript, 600);
      } catch (err) {
        alert('Failed to dispatch message to agent: ' + err.message);
      }
    }

    let currentMobileTab = 'airdrop';
    function switchMobileTab(tabId) {
      currentMobileTab = tabId;
      document.querySelectorAll('.ios-tab-item').forEach(btn => {
        btn.classList.toggle('active', btn.getAttribute('data-tab') === tabId);
      });
      document.querySelectorAll('.mobile-view').forEach(view => {
        view.classList.toggle('active', view.id === 'view-' + tabId);
      });
      if (navigator.vibrate) navigator.vibrate([12]);
    }

    // AirDrop Transfers Logic
    async function loadTransfers() {
      try {
        const res = await fetch('/api/transfers?token=' + encodeURIComponent(serverToken));
        if (!res.ok) return;
        const data = await res.json();
        localTransfers = data.transfers || [];
        renderTransfers();
      } catch (e) {}
    }

    function renderTransfers() {
      const grid = document.getElementById('airdropFilesTray');
      const countEl = document.getElementById('trayCount');
      if (countEl) countEl.innerText = localTransfers ? localTransfers.length : 0;
      if (!grid) return;

      if (!localTransfers || localTransfers.length === 0) {
        grid.innerHTML = '<div class="empty-tray">No files transferred yet.<br>Tap above to AirDrop photos or videos to PC!</div>';
        return;
      }

      grid.innerHTML = localTransfers.slice(0, 10).map(item => {
        const isFromPhone = item.sender === 'mobile';
        const isImage = item.mimeType && item.mimeType.startsWith('image/');
        const isVideo = item.mimeType && item.mimeType.startsWith('video/');
        const isAudio = item.mimeType && item.mimeType.startsWith('audio/');
        const isMedia = isImage || isVideo || isAudio;
        const icon = isImage ? '🖼️' : isVideo ? '🎬' : isAudio ? '🎵' : '📄';
        const formattedSize = formatBytesClient(item.size);
        const direction = isFromPhone ? 'Sent to PC' : 'From PC';

        return \`
          <div class="airdrop-item">
            <div class="airdrop-item-left">
              <span class="airdrop-item-icon">\${icon}</span>
              <div class="airdrop-item-meta">
                <span class="airdrop-item-name" title="\${escapeHtml(item.name)}">\${escapeHtml(item.name)}</span>
                <span class="airdrop-item-sub">\${formattedSize} • \${direction}</span>
              </div>
            </div>
            <div class="airdrop-item-actions">
              \${isMedia ? \`<button class="btn-item-action primary" onclick="openMediaPreview('\${item.id}')">View</button>\` : ''}
              <a class="btn-item-action" href="/api/files/\${item.id}?token=\${encodeURIComponent(serverToken)}&dl=1" download="\${escapeHtml(item.name)}">Get</a>
            </div>
          </div>
        \`;
      }).join('');
    }

    function formatBytesClient(bytes) {
      if (!bytes || bytes <= 0) return '0 B';
      const k = 1024;
      const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
      const i = Math.floor(Math.log(bytes) / Math.log(k));
      return (bytes / Math.pow(k, i)).toFixed(i === 0 ? 0 : 1) + ' ' + sizes[i];
    }

    let toastHideTimer = null;
    function showAirDropToast(options) {
      const toast = document.getElementById('airdropToastBanner');
      const iconWrap = document.getElementById('airdropToastIcon');
      const titleEl = document.getElementById('airdropToastTitle');
      const descEl = document.getElementById('airdropToastDesc');
      const actionBtn = document.getElementById('airdropToastAction');
      const tagEl = document.getElementById('airdropToastTag');
      if (!toast) return;

      if (navigator.vibrate) {
        if (options.type === 'sent') {
          navigator.vibrate([40, 60, 40]);
        } else {
          navigator.vibrate([60, 80, 60, 80]);
        }
      }

      if (options.type === 'sent') {
        iconWrap.className = 'airdrop-toast-icon-wrap sent';
        iconWrap.innerHTML = '<svg viewBox="0 0 24 24" width="20" height="20" stroke="currentColor" fill="none" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6L9 17l-5-5"/></svg>';
        tagEl.innerText = 'SENT';
        tagEl.style.color = '#34C759';
        actionBtn.innerText = 'Dismiss';
        actionBtn.onclick = () => hideAirDropToast();
      } else {
        iconWrap.className = 'airdrop-toast-icon-wrap';
        iconWrap.innerHTML = '<svg viewBox="0 0 24 24" width="20" height="20" stroke="currentColor" fill="none" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>';
        tagEl.innerText = 'AIRDROP';
        tagEl.style.color = '#5AC8FA';
        actionBtn.innerText = 'View';
        actionBtn.onclick = () => {
          hideAirDropToast();
          if (options.transferId) openMediaPreview(options.transferId);
        };
      }

      titleEl.innerText = options.title;
      descEl.innerText = options.fileName + (options.size ? ' • ' + formatBytesClient(options.size) : '');

      clearTimeout(toastHideTimer);
      toast.classList.add('show');
      toastHideTimer = setTimeout(() => {
        hideAirDropToast();
      }, 5500);
    }

    function hideAirDropToast() {
      const toast = document.getElementById('airdropToastBanner');
      if (toast) toast.classList.remove('show');
    }

    async function handleAirDropSelected(files) {
      if (!files || files.length === 0) return;
      const fileList = Array.from(files);
      const input = document.getElementById('airdropFileInput');
      input.value = '';

      for (const file of fileList) {
        await uploadSingleFile(file);
      }
      loadTransfers();
    }

    const MAX_TRANSFER_BYTES_CLIENT = 10 * 1024 * 1024 * 1024;

    function showUploadNotice(text, isError) {
      const progBox = document.getElementById('airdropProgressBox');
      const progName = document.getElementById('airdropProgName');
      const progSpeed = document.getElementById('airdropProgSpeed');
      const barFill = document.getElementById('airdropBarFill');
      progBox.style.display = 'block';
      progName.innerText = text;
      progSpeed.innerText = '';
      barFill.style.width = isError ? '100%' : '0%';
      barFill.style.background = isError ? 'var(--apple-red)' : '';
      setTimeout(() => { progBox.style.display = 'none'; barFill.style.background = ''; }, 3500);
    }

    // entries: [{ file, rel }] where rel is the path inside the folder.
    async function uploadFolderEntries(folderName, entries) {
      if (!entries.length) return;
      let total = 0;
      for (const e of entries) total += e.file.size;
      if (total > MAX_TRANSFER_BYTES_CLIENT) {
        showUploadNotice(folderName + ' is over the 10 GB limit', true);
        return;
      }
      const session = Date.now().toString(36) + Math.random().toString(36).slice(2, 10);
      let done = 0;
      for (const e of entries) {
        done++;
        const query = '&session=' + encodeURIComponent(session) +
          '&folder=' + encodeURIComponent(folderName) +
          '&rel=' + encodeURIComponent(e.rel);
        const ok = await uploadSingleFile(e.file, {
          query: query,
          label: folderName + ' (' + done + '/' + entries.length + ') ' + e.file.name,
          quiet: true
        });
        if (!ok) return;
      }
      try {
        await fetch('/api/upload-folder-done?token=' + encodeURIComponent(serverToken) +
          '&session=' + encodeURIComponent(session), {
          method: 'POST',
          headers: { 'x-notch-token': serverToken }
        });
      } catch (err) {}
      if (navigator.vibrate) navigator.vibrate([30, 60, 30]);
      showAirDropToast({
        type: 'sent',
        title: 'Folder sent to Windows PC',
        fileName: folderName + ' (' + entries.length + ' files)',
        size: total
      });
      loadTransfers();
    }

    async function handleFolderSelected(files) {
      if (!files || files.length === 0) return;
      const list = Array.from(files);
      document.getElementById('airdropFolderInput').value = '';
      const groups = {};
      const loose = [];
      for (const f of list) {
        const rp = f.webkitRelativePath || '';
        const parts = rp.split('/');
        if (parts.length > 1) {
          const top = parts[0];
          (groups[top] = groups[top] || []).push({ file: f, rel: parts.slice(1).join('/') });
        } else {
          loose.push(f);
        }
      }
      for (const top of Object.keys(groups)) {
        await uploadFolderEntries(top, groups[top]);
      }
      for (const f of loose) await uploadSingleFile(f);
      loadTransfers();
    }

    // Walks a dropped directory entry (desktop browsers) into [{ file, rel }].
    function readAllEntries(reader) {
      return new Promise((resolve) => {
        const all = [];
        const pump = () => reader.readEntries((batch) => {
          if (!batch.length) return resolve(all);
          all.push.apply(all, batch);
          pump();
        }, () => resolve(all));
        pump();
      });
    }

    async function collectEntryFiles(entry, prefix, out) {
      if (entry.isFile) {
        await new Promise((resolve) => entry.file((f) => { out.push({ file: f, rel: prefix + entry.name }); resolve(); }, () => resolve()));
      } else if (entry.isDirectory) {
        const children = await readAllEntries(entry.createReader());
        for (const child of children) {
          await collectEntryFiles(child, prefix + entry.name + '/', out);
        }
      }
    }

    async function handleDroppedItems(dataTransfer) {
      const items = Array.from(dataTransfer.items || []);
      const entries = items.map((i) => (i.webkitGetAsEntry ? i.webkitGetAsEntry() : null)).filter(Boolean);
      if (!entries.length) {
        if (dataTransfer.files && dataTransfer.files.length) await handleAirDropSelected(dataTransfer.files);
        return;
      }
      for (const entry of entries) {
        if (entry.isDirectory) {
          const out = [];
          const children = await readAllEntries(entry.createReader());
          for (const child of children) await collectEntryFiles(child, '', out);
          await uploadFolderEntries(entry.name, out);
        } else {
          await new Promise((resolve) => entry.file(async (f) => { await uploadSingleFile(f); resolve(); }, () => resolve()));
        }
      }
      loadTransfers();
    }

    (function wireFolderDrop() {
      const zone = document.getElementById('view-airdrop');
      if (!zone) return;
      zone.addEventListener('dragover', (e) => { e.preventDefault(); });
      zone.addEventListener('drop', (e) => {
        e.preventDefault();
        handleDroppedItems(e.dataTransfer);
      });
    })();

    function uploadSingleFile(file, opts) {
      opts = opts || {};
      return new Promise((resolve) => {
        const progBox = document.getElementById('airdropProgressBox');
        const progName = document.getElementById('airdropProgName');
        const progSpeed = document.getElementById('airdropProgSpeed');
        const barFill = document.getElementById('airdropBarFill');

        if (file.size > MAX_TRANSFER_BYTES_CLIENT) {
          showUploadNotice(file.name + ' is over the 10 GB limit', true);
          resolve(false);
          return;
        }

        progBox.style.display = 'block';
        progName.innerText = opts.label || file.name;
        progSpeed.innerText = '0% • Connecting…';
        barFill.style.width = '0%';
        barFill.style.background = '';

        showIslandTransfer(file.name, 0);

        const xhr = new XMLHttpRequest();
        const uploadUrl = '/api/upload?token=' + encodeURIComponent(serverToken) +
          '&name=' + encodeURIComponent(file.name) +
          '&size=' + file.size +
          '&type=' + encodeURIComponent(file.type || 'application/octet-stream') +
          '&sender=mobile' + (opts.query || '');

        let startTime = Date.now();

        xhr.upload.onprogress = (e) => {
          if (e.lengthComputable && e.total > 0) {
            const percent = Math.min(99, Math.round((e.loaded / e.total) * 100));
            const now = Date.now();
            const elapsed = (now - startTime) / 1000;
            const speedBytesPerSec = elapsed > 0 ? (e.loaded / elapsed) : 0;
            const speedFormatted = (speedBytesPerSec / (1024 * 1024)).toFixed(1) + ' MB/s';

            progSpeed.innerText = percent + '% • ' + speedFormatted;
            barFill.style.width = percent + '%';
            showIslandTransfer(file.name, percent);
          }
        };

        const handleFail = (msg) => {
          progSpeed.innerText = msg || 'Upload failed';
          barFill.style.background = 'var(--apple-red)';
          if (navigator.vibrate) navigator.vibrate([100, 50, 100]);
          setTimeout(() => {
            progBox.style.display = 'none';
            barFill.style.background = '';
            updateDynamicIslandState(activeAgents);
            resolve(false);
          }, 2000);
        };

        xhr.onload = () => {
          if (xhr.status >= 200 && xhr.status < 300) {
            progSpeed.innerText = '100% • Saved to PC';
            barFill.style.width = '100%';

            if (opts.quiet) {
              // Part of a folder: the folder announces itself once when complete.
              resolve(true);
              return;
            }
            if (navigator.vibrate) navigator.vibrate([30, 60, 30]);

            showAirDropToast({
              type: 'sent',
              title: 'Sent to Windows PC',
              fileName: file.name,
              size: file.size
            });

            setTimeout(() => {
              progBox.style.display = 'none';
              updateDynamicIslandState(activeAgents);
              resolve(true);
            }, 700);
          } else if (xhr.status === 413) {
            handleFail('Over the 10 GB limit');
          } else {
            handleFail('Upload error (' + xhr.status + ')');
          }
        };

        xhr.onerror = () => handleFail('Network error');
        xhr.ontimeout = () => handleFail('Upload timed out');
        xhr.onabort = () => handleFail('Upload aborted');

        xhr.open('POST', uploadUrl, true);
        xhr.timeout = 600000; // 10 minutes max
        xhr.setRequestHeader('x-notch-token', serverToken);
        xhr.setRequestHeader('Content-Type', file.type || 'application/octet-stream');
        xhr.send(file);
      });
    }

    function showIslandTransfer(fileName, percent) {
      const island = document.getElementById('dynamicIsland');
      const label = document.getElementById('islandLabel');
      const dot = document.getElementById('islandDot');
      label.innerText = 'AirDrop ' + percent + '% • ' + fileName;
      dot.className = 'pulse-dot working';
    }

    function handleIncomingAirDrop(transfer) {
      if (!transfer) return;
      if (navigator.vibrate) navigator.vibrate([50, 80, 50, 80]);
      localTransfers.unshift(transfer);
      renderTransfers();

      showAirDropToast({
        type: 'received',
        title: 'Received from Windows PC',
        fileName: transfer.name,
        size: transfer.size,
        transferId: transfer.id
      });

      const label = document.getElementById('islandLabel');
      const dot = document.getElementById('islandDot');
      label.innerText = '📥 Received ' + transfer.name;
      dot.className = 'pulse-dot working';

      setTimeout(() => {
        updateDynamicIslandState(activeAgents);
      }, 4000);

      if (transfer.mimeType && (transfer.mimeType.startsWith('image/') || transfer.mimeType.startsWith('video/'))) {
        openMediaPreview(transfer.id);
      }
    }

    function openMediaPreview(transferId) {
      const transfer = localTransfers.find(t => t.id === transferId);
      if (!transfer) return;
      currentPreviewTransfer = transfer;

      const modal = document.getElementById('mediaModalBackdrop');
      const title = document.getElementById('mediaModalTitle');
      const body = document.getElementById('mediaModalBody');
      const dlBtn = document.getElementById('mediaDownloadBtn');

      title.innerText = transfer.name;
      const fileUrl = '/api/files/' + transfer.id + '?token=' + encodeURIComponent(serverToken);
      dlBtn.href = fileUrl + '&dl=1';
      dlBtn.download = transfer.name;

      if (transfer.mimeType && transfer.mimeType.startsWith('image/')) {
        body.innerHTML = '<img src="' + fileUrl + '" alt="' + escapeHtml(transfer.name) + '" />';
      } else if (transfer.mimeType && transfer.mimeType.startsWith('video/')) {
        body.innerHTML = '<video controls autoplay playsinline src="' + fileUrl + '" style="max-width:100%; max-height:60vh;"></video>';
      } else if (transfer.mimeType && transfer.mimeType.startsWith('audio/')) {
        body.innerHTML = '<div style="padding: 24px; text-align: center; width: 100%;"><div style="font-size: 48px; margin-bottom: 16px;">🎵</div><audio controls autoplay src="' + fileUrl + '" style="width: 100%;"></audio></div>';
      } else {
        body.innerHTML = '<div style="padding: 40px; text-align: center; color: var(--text-secondary);"><div style="font-size: 48px; margin-bottom: 12px;">📄</div><div>' + escapeHtml(transfer.name) + '</div><div style="font-size: 12px; margin-top: 6px;">' + formatBytesClient(transfer.size) + '</div></div>';
      }

      modal.style.display = 'flex';
      if (navigator.vibrate) navigator.vibrate([15]);
    }

    function closeMediaModal(e) {
      if (e) e.stopPropagation();
      const modal = document.getElementById('mediaModalBackdrop');
      const body = document.getElementById('mediaModalBody');
      body.innerHTML = '';
      modal.style.display = 'none';
      currentPreviewTransfer = null;
    }

    async function shareCurrentMedia() {
      if (!currentPreviewTransfer) return;
      const url = location.origin + '/api/files/' + currentPreviewTransfer.id + '?token=' + encodeURIComponent(serverToken);
      if (navigator.share) {
        try {
          await navigator.share({
            title: currentPreviewTransfer.name,
            text: 'AirDrop file from Notch',
            url: url
          });
        } catch (e) {}
      } else {
        if (navigator.clipboard) navigator.clipboard.writeText(url);
        alert('File link copied to clipboard!');
      }
    }

    // Connect to Server-Sent Events
    function connectSSE() {
      const evtSource = new EventSource('/events?token=' + encodeURIComponent(serverToken));
      evtSource.onmessage = (event) => {
        try {
          const payload = JSON.parse(event.data);
          if (payload && payload.type === 'airdrop_incoming') {
            handleIncomingAirDrop(payload.transfer || payload.file);
            return;
          }
          activeAgents = payload || [];
          updateDynamicIslandState(activeAgents);
          renderSessions();
          if (currentChatSessionId) loadTranscript();
        } catch (e) {}
      };
      evtSource.onerror = () => {
        evtSource.close();
        setTimeout(connectSSE, 2000);
      };
    }

    window.addEventListener('DOMContentLoaded', () => {
      loadTransfers();
      setTimeout(connectSSE, 200);
    });
  </script>
</body>
</html>`

export function startPhoneRemoteServer(customHandlers?: PhoneRemoteHandlers): Promise<PhoneRemoteInfo> {
  if (customHandlers) configurePhoneHandlers(customHandlers)
  return new Promise((resolve) => {
    if (server && isRunning) {
      void getPhoneRemoteInfo().then(resolve)
      return
    }

    server = http.createServer(async (req, res) => {
      const url = new URL(req.url ?? '/', `http://127.0.0.1:${port}`)
      const clientToken = url.searchParams.get('token')
      const cookies = parseCookies(req.headers.cookie)
      const effectiveToken = clientToken || cookies['notch_remote_token'] || (req.headers['x-notch-token'] as string)

      // Global CORS handling for cross-origin mobile clients and Cloudflare Tunnels
      res.setHeader('Access-Control-Allow-Origin', '*')
      res.setHeader('Access-Control-Allow-Methods', 'GET, POST, OPTIONS, PUT, DELETE')
      res.setHeader('Access-Control-Allow-Headers', 'Content-Type, Authorization, x-notch-token, Range')
      res.setHeader('Access-Control-Expose-Headers', 'Content-Range, Content-Length, Accept-Ranges')

      if (req.method === 'OPTIONS') {
        res.writeHead(204)
        res.end()
        return
      }

      // Service Worker & Static Icon routes (accessible for PWA caching)
      if (url.pathname === '/sw.js') {
        res.writeHead(200, { 'Content-Type': 'application/javascript; charset=utf-8' })
        res.end(SERVICE_WORKER_JS)
        return
      }

      if (url.pathname === '/manifest.json') {
        res.writeHead(200, { 'Content-Type': 'application/manifest+json; charset=utf-8' })
        res.end(renderManifest(token))
        return
      }

      if (url.pathname === '/icon.svg') {
        res.writeHead(200, { 'Content-Type': 'image/svg+xml' })
        res.end(ICON_SVG)
        return
      }

      if (url.pathname === '/icon-192.png') {
        const buf = await getIconBuffer(192)
        res.writeHead(200, { 'Content-Type': 'image/png' })
        res.end(buf)
        return
      }

      if (url.pathname === '/icon-512.png') {
        const buf = await getIconBuffer(512)
        res.writeHead(200, { 'Content-Type': 'image/png' })
        res.end(buf)
        return
      }

      // Authentication verification
      if (effectiveToken !== token) {
        res.writeHead(401, { 'Content-Type': 'text/html; charset=utf-8' })
        res.end(`<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no">
  <title>Notch Remote · Pairing Required</title>
  <style>
    body { background: #000; color: #fff; font-family: -apple-system, BlinkMacSystemFont, sans-serif; display: flex; flex-direction: column; align-items: center; justify-content: center; min-height: 100vh; padding: 24px; text-align: center; }
    .card { background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.12); border-radius: 24px; padding: 32px 24px; max-width: 360px; }
    h2 { font-size: 20px; font-weight: 700; margin-bottom: 8px; }
    p { font-size: 14px; color: rgba(255,255,255,0.6); line-height: 1.5; margin-bottom: 20px; }
    input { width: 100%; box-sizing: border-box; background: rgba(255,255,255,0.1); border: 1px solid rgba(255,255,255,0.2); border-radius: 12px; color: #fff; padding: 12px; font-size: 14px; text-align: center; margin-bottom: 12px; outline: none; }
    button { width: 100%; background: #0A84FF; border: none; color: #fff; border-radius: 12px; padding: 12px; font-size: 15px; font-weight: 600; cursor: pointer; }
  </style>
</head>
<body>
  <div class="card">
    <div style="font-size: 38px; margin-bottom: 12px;">🔒</div>
    <h2>Pairing Required</h2>
    <p>Scan the pairing QR code from Blobi on your PC or enter the pairing token below.</p>
    <input type="text" id="manualToken" placeholder="Paste token here…" />
    <button onclick="location.href = '/?token=' + encodeURIComponent(document.getElementById('manualToken').value.trim())">Connect to PC</button>
  </div>
</body>
</html>`)
        return
      }

      // Root path: Mobile Web Application (sets auth cookie)
      if (url.pathname === '/') {
        const isHttps = req.headers['x-forwarded-proto'] === 'https' || (req.socket as any)?.encrypted
        const cookieStr = isHttps
          ? `notch_remote_token=${token}; Path=/; Max-Age=31536000; SameSite=None; Secure`
          : `notch_remote_token=${token}; Path=/; Max-Age=31536000; SameSite=Lax`

        res.writeHead(200, {
          'Content-Type': 'text/html; charset=utf-8',
          'Set-Cookie': cookieStr,
        })
        res.end(renderMobileApp(token))
        return
      }

      // SSE Events Stream: Real-time agent status pushing (unbuffered for Cloudflare)
      if (url.pathname === '/events') {
        res.writeHead(200, {
          'Content-Type': 'text/event-stream; charset=utf-8',
          'Cache-Control': 'no-cache, no-transform',
          'Connection': 'keep-alive',
          'X-Accel-Buffering': 'no',
          'Access-Control-Allow-Origin': '*',
        })
        res.write(': connected\n\n')
        res.write(`data: ${JSON.stringify(phoneHandlers.getAgentSessionsSnapshot ? phoneHandlers.getAgentSessionsSnapshot() : [])}\n\n`)
        sseClients.push(res)

        const pingInterval = setInterval(() => {
          try {
            res.write(': ping\n\n')
          } catch {
            clearInterval(pingInterval)
          }
        }, 15000)

        req.on('close', () => {
          clearInterval(pingInterval)
          sseClients = sseClients.filter((c) => c !== res)
        })
        return
      }

      // API: Get Agent Transcript
      if (url.pathname === '/api/transcript') {
        const sessionId = url.searchParams.get('sessionId')
        if (!sessionId) {
          res.writeHead(400, { 'Content-Type': 'application/json' })
          res.end(JSON.stringify({ error: 'Missing sessionId' }))
          return
        }
        const transcript = phoneHandlers.getTranscript ? phoneHandlers.getTranscript(sessionId) : []
        res.writeHead(200, { 'Content-Type': 'application/json' })
        res.end(JSON.stringify({ transcript }))
        return
      }

      // API: Allow / Deny Approval Decision
      if (url.pathname === '/api/decision' && req.method === 'POST') {
        let body = ''
        req.on('data', (c) => (body += c))
        req.on('end', () => {
          try {
            const data = JSON.parse(body)
            const resolved = phoneHandlers.resolvePendingAgent ? phoneHandlers.resolvePendingAgent(data.sessionId, data.decision, data.answers) : false
            broadcastAgentsToPhones()
            res.writeHead(200, { 'Content-Type': 'application/json' })
            res.end(JSON.stringify({ success: resolved }))
          } catch {
            res.writeHead(400).end()
          }
        })
        return
      }

      // API: Custom Message / Reply / Dispatch to Agent
      if (url.pathname === '/api/message' && req.method === 'POST') {
        let body = ''
        req.on('data', (c) => (body += c))
        req.on('end', async () => {
          try {
            const data = JSON.parse(body)
            let handled = false
            if (data.text) {
              handled = phoneHandlers.sendAgentMessage ? await phoneHandlers.sendAgentMessage(data.sessionId, data.text) : false
            } else if (data.decision) {
              handled = phoneHandlers.resolvePendingAgent ? phoneHandlers.resolvePendingAgent(data.sessionId, data.decision, data.input) : false
            }
            broadcastAgentsToPhones()
            res.writeHead(200, { 'Content-Type': 'application/json' })
            res.end(JSON.stringify({ success: handled }))
          } catch {
            res.writeHead(400).end()
          }
        })
        return
      }

      // API: Direct High-Speed Streaming File Upload (No Size Limit)
      if (url.pathname === '/api/upload' && req.method === 'POST') {
        const rawName = url.searchParams.get('name') || `file_${Date.now()}`
        const size = parseInt(url.searchParams.get('size') || '0', 10)
        const type = url.searchParams.get('type') || getMimeType(rawName)
        const sender = (url.searchParams.get('sender') || 'mobile') as 'mobile' | 'laptop'

        const tooLarge = () => {
          res.writeHead(413, { 'Content-Type': 'application/json', 'Access-Control-Allow-Origin': '*' })
          res.end(JSON.stringify({ error: 'File exceeds the 10 GB transfer limit' }))
        }
        if (size > MAX_TRANSFER_BYTES) {
          tooLarge()
          req.resume()
          return
        }

        // Folder upload: each file arrives with its folder session and relative
        // path, and is written into a real folder tree under the drops directory.
        const sessionId = url.searchParams.get('session')
        const folderName = url.searchParams.get('folder') || 'Folder'
        const relPath = url.searchParams.get('rel') || rawName
        let folderSession: FolderSession | null = null
        let targetPath: string
        if (sessionId) {
          folderSession = getFolderSession(sessionId, folderName)
          if (folderSession.bytes + size > MAX_TRANSFER_BYTES) {
            tooLarge()
            req.resume()
            return
          }
          const resolved = resolveInsideFolder(folderSession.dir, relPath)
          if (!resolved) {
            res.writeHead(400, { 'Content-Type': 'application/json', 'Access-Control-Allow-Origin': '*' })
            res.end(JSON.stringify({ error: 'Invalid file path' }))
            req.resume()
            return
          }
          targetPath = resolved
          try {
            fs.mkdirSync(path.dirname(targetPath), { recursive: true })
          } catch {}
        } else {
          targetPath = getSafeFilePath(getDropDirectory(), rawName)
        }
        const outStream = fs.createWriteStream(targetPath)

        let received = 0
        let aborted = false
        req.on('data', (chunk: Buffer) => {
          received += chunk.length
          if (received > MAX_TRANSFER_BYTES && !aborted) {
            aborted = true
            req.unpipe(outStream)
            outStream.destroy()
            try {
              fs.rmSync(targetPath, { force: true })
            } catch {}
            tooLarge()
          }
        })

        req.pipe(outStream)

        outStream.on('finish', () => {
          const stat = fs.existsSync(targetPath) ? fs.statSync(targetPath) : { size: 0 }
          if (folderSession) {
            // Part of a folder: counted now, announced once by /api/upload-folder-done.
            folderSession.bytes += stat.size
            folderSession.files += 1
            res.writeHead(200, { 'Content-Type': 'application/json', 'Access-Control-Allow-Origin': '*' })
            res.end(JSON.stringify({ success: true }))
            return
          }
          const fileId = crypto.randomUUID()
          const transferItem: AirDropTransfer = {
            id: fileId,
            name: path.basename(targetPath),
            size: stat.size || size,
            mimeType: type,
            sender,
            timestamp: Date.now(),
            filePath: targetPath,
            downloadUrl: `/api/files/${fileId}?token=${token}`,
          }
          addTransfer(transferItem)
          broadcastTransfer(transferItem)

          res.writeHead(200, {
            'Content-Type': 'application/json',
            'Access-Control-Allow-Origin': '*',
          })
          res.end(JSON.stringify({ success: true, file: transferItem }))
        })

        outStream.on('error', (err) => {
          try {
            if (fs.existsSync(targetPath)) fs.unlinkSync(targetPath)
          } catch {}
          res.writeHead(500, { 'Content-Type': 'application/json' })
          res.end(JSON.stringify({ error: err.message }))
        })

        req.on('error', (err) => {
          outStream.destroy()
          try {
            if (fs.existsSync(targetPath)) fs.unlinkSync(targetPath)
          } catch {}
          res.writeHead(500, { 'Content-Type': 'application/json' })
          res.end(JSON.stringify({ error: err.message }))
        })

        req.on('close', () => {
          if (!req.complete) {
            outStream.destroy()
            try {
              if (fs.existsSync(targetPath)) fs.unlinkSync(targetPath)
            } catch {}
          }
        })
        return
      }

      // API: Folder upload finished: announce the assembled folder as one transfer
      if (url.pathname === '/api/upload-folder-done' && req.method === 'POST') {
        const session = folderSessions.get(url.searchParams.get('session') || '')
        if (!session) {
          res.writeHead(404, { 'Content-Type': 'application/json' }).end(JSON.stringify({ error: 'Unknown folder session' }))
          return
        }
        folderSessions.delete(url.searchParams.get('session') || '')
        const fileId = crypto.randomUUID()
        const item: AirDropTransfer = {
          id: fileId,
          name: `${session.name}.zip`,
          size: session.bytes,
          mimeType: 'application/zip',
          sender: 'mobile',
          timestamp: Date.now(),
          filePath: session.dir,
          downloadUrl: `/api/files/${fileId}?token=${token}`,
        }
        addTransfer(item)
        broadcastTransfer(item)
        res.writeHead(200, { 'Content-Type': 'application/json', 'Access-Control-Allow-Origin': '*' })
        res.end(JSON.stringify({ success: true, file: item, files: session.files }))
        return
      }

      // API: Direct High-Speed Download / Media Streaming (Range Partial Content)
      if (url.pathname.startsWith('/api/files/')) {
        const fileId = url.pathname.replace('/api/files/', '').split('/')[0].split('?')[0]
        const transfer = transfers.find((t) => t.id === fileId)
        if (!transfer || !transfer.filePath || !fs.existsSync(transfer.filePath)) {
          res.writeHead(404, { 'Content-Type': 'text/plain' }).end('File Not Found')
          return
        }

        // A received folder is served as a zip built on the fly.
        if (fs.statSync(transfer.filePath).isDirectory()) {
          const folder = transfer.filePath
          res.writeHead(200, {
            'Content-Type': 'application/zip',
            'Content-Disposition': `attachment; filename="${encodeURIComponent(transfer.name)}"`,
          })
          const archive = archiver('zip', { zlib: { level: 6 } })
          archive.on('error', () => res.destroy())
          res.on('close', () => archive.abort())
          archive.pipe(res)
          archive.directory(folder, path.basename(folder))
          archive.finalize().catch(() => res.destroy())
          return
        }

        const filePath = transfer.filePath
        const stat = fs.statSync(filePath)
        const totalSize = stat.size
        const range = req.headers.range

        if (range) {
          const parts = range.replace(/bytes=/, '').split('-')
          const start = parseInt(parts[0], 10)
          const end = parts[1] ? parseInt(parts[1], 10) : totalSize - 1
          const chunksize = end - start + 1
          const fileStream = fs.createReadStream(filePath, { start, end })

          res.writeHead(206, {
            'Content-Range': `bytes ${start}-${end}/${totalSize}`,
            'Accept-Ranges': 'bytes',
            'Content-Length': chunksize,
            'Content-Type': transfer.mimeType || 'application/octet-stream',
          })
          fileStream.pipe(res)
        } else {
          const isDownload = url.searchParams.get('dl') === '1'
          res.writeHead(200, {
            'Content-Length': totalSize,
            'Content-Type': transfer.mimeType || 'application/octet-stream',
            'Accept-Ranges': 'bytes',
            'Content-Disposition': isDownload
              ? `attachment; filename="${encodeURIComponent(transfer.name)}"`
              : `inline; filename="${encodeURIComponent(transfer.name)}"`,
          })
          fs.createReadStream(filePath).pipe(res)
        }
        return
      }

      // API: List Recent AirDrop Transfers
      if (url.pathname === '/api/transfers' && req.method === 'GET') {
        res.writeHead(200, { 'Content-Type': 'application/json' })
        res.end(JSON.stringify({ transfers: getTransfers() }))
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
  stopPublicTunnel()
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

  const tunnel = getPublicTunnelInfo()
  let publicUrl: string | null = null
  let publicQrDataUrl: string | null = null

  if (tunnel.active && tunnel.url) {
    publicUrl = `${tunnel.url}/?token=${token}`
    try {
      publicQrDataUrl = await QRCode.toDataURL(publicUrl, {
        margin: 1,
        width: 220,
        color: {
          dark: '#000000',
          light: '#ffffff',
        },
      })
    } catch {}
  }

  return {
    enabled: isRunning,
    url,
    ip: getLocalIp(),
    port,
    token,
    qrDataUrl,
    clientCount: sseClients.length,
    globalSharing: tunnel.active,
    publicUrl,
    publicQrDataUrl,
    tunnelProvider: tunnel.provider,
  }
}

export async function toggleGlobalSharing(enable: boolean): Promise<PhoneRemoteInfo> {
  if (enable) {
    if (!isRunning) {
      await startPhoneRemoteServer()
    }
    await startPublicTunnel(port)
  } else {
    stopPublicTunnel()
  }
  return getPhoneRemoteInfo()
}
