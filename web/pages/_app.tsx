import React from 'react'
import type { AppProps } from 'next/app'
import Head from 'next/head'
import '../styles/compiled.css'

export default function App({ Component, pageProps }: AppProps) {
  return (
    <>
      <Head>
        <title>Blobi — A Living Notch for Windows</title>
        <meta name="description" content="Blobi: A living notch for Windows. Your music, focus, files and tools, one hover away." />
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <link rel="icon" href="/favicon.ico" />
      </Head>
      <Component {...pageProps} />
    </>
  )
}
