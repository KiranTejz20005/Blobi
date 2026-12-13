// Downloads the portable cloudflared.exe the phone tunnel needs into resources/bin.
const fs = require('fs')
const path = require('path')
const https = require('https')

const url = 'https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe'
const out = path.join(__dirname, '..', 'resources', 'bin', 'cloudflared.exe')
fs.mkdirSync(path.dirname(out), { recursive: true })

function get(u, hops = 0) {
  https.get(u, (res) => {
    if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location && hops < 5) return get(res.headers.location, hops + 1)
    if (res.statusCode !== 200) { console.error('download failed:', res.statusCode); process.exit(1) }
    res.pipe(fs.createWriteStream(out)).on('finish', () => console.log('wrote', out))
  }).on('error', (e) => { console.error(e.message); process.exit(1) })
}
get(url)
