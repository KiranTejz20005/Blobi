import os from 'os'

/** Finds primary local IPv4 address */
export const getLocalIp = (): string => {
  const nets = os.networkInterfaces()
  for (const name of Object.keys(nets)) {
    for (const net of nets[name] ?? []) {
      if (net.family === 'IPv4' && !net.internal) {
        return net.address
      }
    }
  }
  return '127.0.0.1'
}

/** Generates pairing URL for the given port and token */
export const getPairingUrl = (port: number, token: string): string => {
  const ip = getLocalIp()
  return `http://${ip}:${port}/?token=${token}`
}

/** Formats byte counts into human-readable strings (e.g. 1.2 MB, 4.5 GB) */
export const formatBytes = (bytes: number): string => {
  if (!bytes || bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(k)), sizes.length - 1)
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`
}
