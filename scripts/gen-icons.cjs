const fs = require('fs');
const sharp = require('sharp');

const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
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
  <rect x="76" y="60" width="360" height="92" rx="46" fill="#0A0A0C" stroke="rgba(255,255,255,0.2)" stroke-width="3"/>
  <circle cx="128" cy="106" r="26" fill="#1C1C1E" stroke="rgba(255,255,255,0.22)" stroke-width="2"/>
  <ellipse cx="122" cy="104" rx="3.5" ry="5.5" fill="#38BDF8"/>
  <ellipse cx="134" cy="104" rx="3.5" ry="5.5" fill="#38BDF8"/>
  <path d="M 123 115 Q 128 120 133 115" stroke="#ffffff" stroke-width="2" fill="none" stroke-linecap="round"/>
  <rect x="172" y="98" width="140" height="16" rx="8" fill="rgba(255,255,255,0.15)"/>
  <circle cx="390" cy="106" r="9" fill="#34C759"/>
  <circle cx="256" cy="324" r="120" fill="#141417" stroke="rgba(255,255,255,0.18)" stroke-width="5"/>
  <ellipse cx="216" cy="304" rx="14" ry="22" fill="#38BDF8"/>
  <ellipse cx="296" cy="304" rx="14" ry="22" fill="#38BDF8"/>
  <ellipse cx="219" cy="300" rx="5" ry="8" fill="#ffffff"/>
  <ellipse cx="299" cy="300" rx="5" ry="8" fill="#ffffff"/>
  <circle cx="196" cy="328" r="10" fill="rgba(244,114,182,0.45)"/>
  <circle cx="316" cy="328" r="10" fill="rgba(244,114,182,0.45)"/>
  <path d="M 226 358 Q 256 390 286 358" stroke="#ffffff" stroke-width="7" fill="none" stroke-linecap="round"/>
</svg>`;

async function main() {
  await sharp(Buffer.from(svg)).resize(192, 192).png().toFile('resources/phone-icon-192.png');
  await sharp(Buffer.from(svg)).resize(512, 512).png().toFile('resources/phone-icon-512.png');
  console.log('Successfully generated resources/phone-icon-192.png and resources/phone-icon-512.png!');
}

main().catch(err => {
  console.error(err);
  process.exit(1);
});
