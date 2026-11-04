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
