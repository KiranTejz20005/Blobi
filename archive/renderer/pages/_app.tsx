import type { AppProps } from 'next/app'
import { MotionConfig } from 'motion/react'

import '../styles/globals.css'
import { installBridge } from '../lib/bridge'

// Under Tauri there is no preload; give the page the same window.bridge Electron's preload provides.
installBridge()

function MyApp({ Component, pageProps }: AppProps) {
  return (
    <>
      {/* Windows' "Animation effects" off: everything moves without the travel. */}
      <MotionConfig reducedMotion="user">
        <Component {...pageProps} />
      </MotionConfig>
    </>
  )
}

export default MyApp
