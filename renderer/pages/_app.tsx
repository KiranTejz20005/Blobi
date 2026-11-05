import type { AppProps } from 'next/app'
import { MotionConfig } from 'motion/react'

import '../styles/globals.css'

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
