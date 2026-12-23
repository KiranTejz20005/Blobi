import { useEffect } from 'react'
import { useRouter } from 'next/router'

export default function Custom404() {
  const router = useRouter()

  useEffect(() => {
    void router.replace('/home')
  }, [router])

  return (
    <div
      suppressHydrationWarning
      className="flex h-screen w-screen items-center justify-center bg-transparent text-white/50 text-xs select-none"
    >
      Redirecting…
    </div>
  )
}
