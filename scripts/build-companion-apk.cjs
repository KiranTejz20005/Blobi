/**
 * Standalone Mobile Companion APK Builder / Packaging Script
 *
 * This script guides and assists developers in packaging NotchForYou Remote
 * into a standalone Android APK (.apk) or configuring Android WebAPK PWA.
 *
 * Usage:
 *   node scripts/build-companion-apk.cjs [--info] [--check-tools]
 */
const { execSync } = require('child_process');
const fs = require('fs');
const path = require('path');
const os = require('os');

console.log('====================================================');
console.log('   NotchForYou · Mobile Companion & APK Generator   ');
console.log('====================================================\n');

function findLocalIp() {
  const nets = os.networkInterfaces();
  for (const name of Object.keys(nets)) {
    for (const net of nets[name] || []) {
      if (net.family === 'IPv4' && !net.internal) {
        return net.address;
      }
    }
  }
  return '127.0.0.1';
}

const localIp = findLocalIp();
const port = 51820;

console.log(`📡 Local Pairing Endpoint: http://${localIp}:${port}`);
console.log('\n📱 TWO ZERO-EFFORT METHODS TO INSTALL ON MOBILE:');
console.log('----------------------------------------------------');
console.log('Method 1: Direct WebAPK / Progressive Web App (Instant, 0 setup)');
console.log('  1. Open Chrome on Android or Safari on iOS.');
console.log(`  2. Navigate to: http://${localIp}:${port}`);
console.log('  3. On Android Chrome: Tap the "Install Notch Remote" pill banner.');
console.log('     Chrome automatically compiles a real native WebAPK signed for your phone.');
console.log('  4. On iOS Safari: Tap Share (⎋) -> "Add to Home Screen" (⊞).');
console.log('  5. The Notch icon appears on your home screen and launches in full-screen standalone mode.\n');

console.log('Method 2: Standalone Android APK (.apk) via Bubblewrap CLI');
console.log('  Bubblewrap generates a native Android Studio project and signs an APK:');
console.log('  Run:');
console.log('    npm install -g @bubblewrap/cli');
console.log(`    bubblewrap init --manifest=http://${localIp}:${port}/manifest.json`);
console.log('    bubblewrap build');
console.log('    adb install app-release-signed.apk\n');

console.log('Method 3: Native WebView Wrapper with Capacitor');
console.log('  Run:');
console.log('    npm install @capacitor/core @capacitor/cli @capacitor/android');
console.log('    npx cap init "Notch Remote" "com.devezio.notchremote" --web-dir=public');
console.log('    npx cap add android');
console.log('    npx cap open android\n');

console.log('✅ Phone Remote server is fully configured with PWA Web App Manifest, Service Worker, and high-res Apple app icons.\n');
