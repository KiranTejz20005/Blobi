const fs = require('fs');
const path = require('path');
const sharp = require('sharp');

const SOURCE_IMAGE = 'C:/Users/kooth/.gemini/antigravity/brain/ee8fa205-bab2-4bb6-8c82-91d12b784116/.user_uploaded/media_1793851485258_8ad9214c.jpg';

// Standard Windows ICO sizes
const ICO_SIZES = [16, 24, 32, 48, 64, 128, 256];

async function generateAssets() {
  console.log('[Logo Generator] Processing source image from:', SOURCE_IMAGE);

  if (!fs.existsSync(SOURCE_IMAGE)) {
    throw new Error('Source image not found: ' + SOURCE_IMAGE);
  }

  // 1. Extract the squircle bounding box and resize to 1024x1024
  // The squircle boundaries inside the 1024x1024 image are: left 54, top 62, width 916, height 908
  const trimmedSquircle = await sharp(SOURCE_IMAGE)
    .extract({ left: 54, top: 62, width: 916, height: 908 })
    .resize(1024, 1024, { fit: 'fill' })
    .toBuffer();

  // 2. High-precision continuous squircle mask (Apple-grade super-ellipse corner curvature)
  const squircleMask = Buffer.from(`
    <svg width="1024" height="1024" viewBox="0 0 1024 1024" xmlns="http://www.w3.org/2000/svg">
      <rect x="0" y="0" width="1024" height="1024" rx="228" ry="228" fill="#ffffff" />
    </svg>
  `);

  // Masked 1024x1024 master PNG with transparent corners
  const master1024Buffer = await sharp(trimmedSquircle)
    .composite([{ input: squircleMask, blend: 'dest-in' }])
    .png({ quality: 100, compressionLevel: 9 })
    .toBuffer();

  // Full-bleed 1024x1024 image (for square contexts that clip themselves, or app icons)
  const masterSquareBuffer = await sharp(trimmedSquircle)
    .png({ quality: 100 })
    .toBuffer();

  const resourcesDir = path.join(__dirname, '..', 'resources');
  const appxDir = path.join(resourcesDir, 'appx');
  fs.mkdirSync(appxDir, { recursive: true });

  // 3. Save resources/icon.png (512x512 transparent app icon)
  const icon512 = await sharp(master1024Buffer).resize(512, 512).png().toBuffer();
  fs.writeFileSync(path.join(resourcesDir, 'icon.png'), icon512);
  console.log('[Logo Generator] Wrote resources/icon.png (512x512)');

  // 4. Save phone PWA icons
  const phone192 = await sharp(master1024Buffer).resize(192, 192).png().toBuffer();
  const phone512 = await sharp(master1024Buffer).resize(512, 512).png().toBuffer();
  fs.writeFileSync(path.join(resourcesDir, 'phone-icon-192.png'), phone192);
  fs.writeFileSync(path.join(resourcesDir, 'phone-icon-512.png'), phone512);
  console.log('[Logo Generator] Wrote phone-icon-192.png and phone-icon-512.png');

  // 5. Generate Windows multi-resolution icon.ico
  console.log('[Logo Generator] Building Windows multi-res icon.ico with sizes:', ICO_SIZES);
  const pngBuffers = await Promise.all(
    ICO_SIZES.map(size => sharp(master1024Buffer).resize(size, size).png().toBuffer())
  );

  // Pack Windows ICO header & directory
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // 1 = icon
  header.writeUInt16LE(ICO_SIZES.length, 4);

  let offset = 6 + 16 * ICO_SIZES.length;
  const entries = ICO_SIZES.map((size, i) => {
    const entry = Buffer.alloc(16);
    entry.writeUInt8(size >= 256 ? 0 : size, 0); // 0 means 256px
    entry.writeUInt8(size >= 256 ? 0 : size, 1);
    entry.writeUInt8(0, 2); // color palette (0 = no palette)
    entry.writeUInt8(0, 3); // reserved
    entry.writeUInt16LE(1, 4); // color planes
    entry.writeUInt16LE(32, 6); // bits per pixel
    entry.writeUInt32LE(pngBuffers[i].length, 8); // image size in bytes
    entry.writeUInt32LE(offset, 12); // offset in file
    offset += pngBuffers[i].length;
    return entry;
  });

  const icoBuffer = Buffer.concat([header, ...entries, ...pngBuffers]);
  fs.writeFileSync(path.join(resourcesDir, 'icon.ico'), icoBuffer);
  console.log('[Logo Generator] Wrote resources/icon.ico (' + icoBuffer.length + ' bytes)');

  // 6. Microsoft Store appx tiles
  const appxSizes = {
    'StoreLogo.png': 50,
    'Square44x44Logo.png': 44,
    'SmallTile.png': 71,
    'Square150x150Logo.png': 150,
    'LargeTile.png': 310,
  };
  for (const [filename, size] of Object.entries(appxSizes)) {
    await sharp(master1024Buffer).resize(size, size).png().toFile(path.join(appxDir, filename));
  }
  // Wide310x150Logo: centered logo on tile color
  const wideLogo = await sharp(master1024Buffer).resize(150, 150).png().toBuffer();
  await sharp({ create: { width: 310, height: 150, channels: 4, background: '#0A84FF' } })
    .composite([{ input: wideLogo, left: 80, top: 0 }])
    .png()
    .toFile(path.join(appxDir, 'Wide310x150Logo.png'));
  console.log('[Logo Generator] Wrote Microsoft Store tile images in resources/appx/');

  // 7. Update renderer and app public logo images
  const rendererLogoDir = path.join(__dirname, '..', 'renderer', 'public', 'images');
  fs.mkdirSync(rendererLogoDir, { recursive: true });
  fs.writeFileSync(path.join(rendererLogoDir, 'logo.png'), icon512);

  const appLogoDir = path.join(__dirname, '..', 'app', 'images');
  fs.mkdirSync(appLogoDir, { recursive: true });
  fs.writeFileSync(path.join(appLogoDir, 'logo.png'), icon512);
  console.log('[Logo Generator] Wrote renderer/public/images/logo.png and app/images/logo.png');

  // 8. Update Web landing page mascot and icon assets
  const webAistudioDir = path.join(__dirname, '..', 'web', 'public', 'assets', 'aistudio');
  fs.mkdirSync(webAistudioDir, { recursive: true });
  fs.writeFileSync(path.join(webAistudioDir, 'Glossy_Blue_Blob_Notch_Mascot_213428ad.png'), master1024Buffer);

  const webScreenshotsDir = path.join(__dirname, '..', 'web', 'public', 'assets', 'screenshots');
  fs.mkdirSync(webScreenshotsDir, { recursive: true });
  fs.writeFileSync(path.join(webScreenshotsDir, 'icon.png'), icon512);
  console.log('[Logo Generator] Wrote web landing & onboarding assets (Glossy_Blue_Blob_Notch_Mascot_213428ad.png & icon.png)');

  console.log('[Logo Generator] All application, installer, and onboarding logo assets successfully generated!');
}

generateAssets().catch(err => {
  console.error('[Logo Generator] Failed to generate logo assets:', err);
  process.exit(1);
});

