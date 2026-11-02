import type { AppProps } from 'next/app'
import { MotionConfig } from 'motion/react'

import '../styles/globals.css'

function MyApp({ Component, pageProps }: AppProps) {
  return (
    <>
      {/* Native typography matching Windows and Apple HIG precision */}
      <style jsx global>{`
        html {
          font-family: -apple-system, BlinkMacSystemFont, "Segoe UI Variable", "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
        }
      `}</style>
      {/* Windows' "Animation effects" off: everything moves without the travel. */}
      <MotionConfig reducedMotion="user">
        <Component {...pageProps} />
      </MotionConfig>
    </>
  )
}

export default MyApp
