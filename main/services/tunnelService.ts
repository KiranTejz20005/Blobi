import { spawn, type ChildProcess } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join } from 'node:path'

let electronApp: any = null
try {
  // eslint-disable-next-line @typescript-eslint/no-var-requires, @typescript-eslint/no-require-imports
  electronApp = require('electron')?.app
} catch {}

interface TunnelInfo {
  active: boolean
  url: string | null
  provider: 'cloudflare' | 'ssh' | null
}

let activeProcess: ChildProcess | null = null
let currentInfo: TunnelInfo = {
  active: false,
  url: null,
  provider: null,
}

/** Locate portable cloudflared binary */
function findCloudflaredBinary(): string | null {
  const candidates: string[] = []

  // 1. Packaged Electron resources
  if (electronApp && electronApp.isPackaged) {
    candidates.push(join(process.resourcesPath, 'bin', 'cloudflared.exe'))
    candidates.push(join(process.resourcesPath, 'cloudflared.exe'))
  }

  // 2. Local workspace dev folder
  candidates.push(join(process.cwd(), 'resources', 'bin', 'cloudflared.exe'))

  // 3. System paths
  candidates.push('C:\\Program Files\\cloudflared\\cloudflared.exe')
  candidates.push('C:\\Program Files (x86)\\cloudflared\\cloudflared.exe')

  for (const p of candidates) {
    if (existsSync(p)) return p
  }

  return 'cloudflared' // Try PATH
}

export async function startPublicTunnel(localPort: number): Promise<TunnelInfo> {
  // If already active, return current info
  if (activeProcess && currentInfo.active && currentInfo.url) {
    return currentInfo
  }

  // Stop any dangling process first
  stopPublicTunnel()

  const cfBin = findCloudflaredBinary()

  try {
    const res = await startCloudflareTunnel(cfBin, localPort)
    currentInfo = {
      active: true,
      url: res.url,
      provider: 'cloudflare',
    }
    return currentInfo
  } catch (cfErr: any) {
    console.warn('[Tunnel] Cloudflare quick tunnel failed, falling back to SSH tunnel:', cfErr?.message)
    try {
      const res = await startSshTunnel(localPort)
      currentInfo = {
        active: true,
        url: res.url,
        provider: 'ssh',
      }
      return currentInfo
    } catch (sshErr: any) {
      console.error('[Tunnel] All tunnel providers failed:', sshErr?.message)
      throw new Error(`Failed to establish public tunnel: ${cfErr?.message || sshErr?.message}`)
    }
  }
}

function startCloudflareTunnel(bin: string | null, localPort: number): Promise<{ url: string }> {
  return new Promise((resolve, reject) => {
    if (!bin) return reject(new Error('cloudflared binary not found'))

    const child = spawn(bin, ['tunnel', '--no-autoupdate', '--url', `http://127.0.0.1:${localPort}`], {
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
    })

    activeProcess = child
    let settled = false

    const timeout = setTimeout(() => {
      if (!settled) {
        settled = true
        child.kill()
        reject(new Error('Cloudflare tunnel startup timed out'))
      }
    }, 25000)

    const checkOutput = (data: Buffer) => {
      const text = data.toString()
      // Cloudflare outputs: https://<subdomain>.trycloudflare.com
      const match = text.match(/https:\/\/[a-zA-Z0-9-]+\.trycloudflare\.com/)
      if (match && !settled) {
        settled = true
        clearTimeout(timeout)
        resolve({ url: match[0] })
      }
    }

    child.stdout.on('data', checkOutput)
    child.stderr.on('data', checkOutput)

    child.on('error', (err) => {
      if (!settled) {
        settled = true
        clearTimeout(timeout)
        reject(err)
      }
    })

    child.on('exit', (code) => {
      if (!settled) {
        settled = true
        clearTimeout(timeout)
        reject(new Error(`cloudflared exited early with code ${code}`))
      }
      if (activeProcess === child) {
        activeProcess = null
        currentInfo = { active: false, url: null, provider: null }
      }
    })
  })
}

function startSshTunnel(localPort: number): Promise<{ url: string }> {
  return new Promise((resolve, reject) => {
    const child = spawn(
      'ssh',
      [
        '-o',
        'StrictHostKeyChecking=no',
        '-o',
        'ServerAliveInterval=30',
        '-R',
        `80:127.0.0.1:${localPort}`,
        'nokey@localhost.run',
      ],
      {
        windowsHide: true,
        stdio: ['ignore', 'pipe', 'pipe'],
      }
    )

    activeProcess = child
    let settled = false

    const timeout = setTimeout(() => {
      if (!settled) {
        settled = true
        child.kill()
        reject(new Error('SSH tunnel startup timed out'))
      }
    }, 20000)

    const checkOutput = (data: Buffer) => {
      const text = data.toString()
      // localhost.run outputs: https://<subdomain>.lhr.life or similar
      const match = text.match(/https:\/\/[a-zA-Z0-9-.]+\.lhr\.life/)
      if (match && !settled) {
        settled = true
        clearTimeout(timeout)
        resolve({ url: match[0] })
      }
    }

    child.stdout.on('data', checkOutput)
    child.stderr.on('data', checkOutput)

    child.on('error', (err) => {
      if (!settled) {
        settled = true
        clearTimeout(timeout)
        reject(err)
      }
    })

    child.on('exit', (code) => {
      if (!settled) {
        settled = true
        clearTimeout(timeout)
        reject(new Error(`SSH tunnel exited with code ${code}`))
      }
      if (activeProcess === child) {
        activeProcess = null
        currentInfo = { active: false, url: null, provider: null }
      }
    })
  })
}

export function stopPublicTunnel(): void {
  if (activeProcess) {
    try {
      activeProcess.kill('SIGINT')
      activeProcess.kill('SIGTERM')
    } catch {}
    activeProcess = null
  }
  currentInfo = {
    active: false,
    url: null,
    provider: null,
  }
}

export function getPublicTunnelInfo(): TunnelInfo {
  return { ...currentInfo }
}
