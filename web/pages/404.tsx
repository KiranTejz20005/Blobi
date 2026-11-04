import React, { useEffect } from 'react'
import { useRouter } from 'next/router'
import Link from 'next/link'

export default function Custom404() {
  const router = useRouter()

  useEffect(() => {
    void router.replace('/')
  }, [router])

  return (
    <div
      suppressHydrationWarning
      className="flex min-h-screen flex-col items-center justify-center bg-black text-white p-6 text-center select-none"
    >
      <h1 className="text-3xl font-bold mb-2">Page Not Found</h1>
      <p className="text-sm text-white/60 mb-6">Redirecting you to the home page…</p>
      <Link
        href="/"
        className="rounded-full bg-white/10 px-5 py-2 text-xs font-semibold text-white hover:bg-white/20 transition-colors"
      >
        Return to Home
      </Link>
    </div>
  )
}
