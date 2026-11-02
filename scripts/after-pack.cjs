const fs = require('fs')
const path = require('path')

/**
 * Strips optional Chromium binaries not required by NotchForYou:
 * - dxcompiler.dll (24.4 MB) & dxil.dll (1.4 MB): WebGPU DirectX shader compilers
 * - vk_swiftshader.dll (5.25 MB) & vk_swiftshader_icd.json: Vulkan software fallback
 */
exports.default = async function afterPack(context) {
  const dir = context.appOutDir
  const drop = [
    'dxcompiler.dll',
    'dxil.dll',
    'vk_swiftshader.dll',
    'vk_swiftshader_icd.json',
  ]

  for (const name of drop) {
    const target = path.join(dir, name)
    if (fs.existsSync(target)) {
      try {
        fs.unlinkSync(target)
        console.log(`[afterPack] Removed unused: ${name}`)
      } catch (err) {
        console.warn(`[afterPack] Failed to remove ${name}:`, err.message)
      }
    }
  }
}
