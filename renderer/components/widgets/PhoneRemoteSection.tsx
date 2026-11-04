import React, { useState, useEffect } from 'react'
import { Smartphone, RotateCw, Copy, Check, ShieldCheck, Wifi } from 'lucide-react'
import type { PhoneRemoteInfo } from '../../../shared/types/phone'

export const PhoneRemoteSection: React.FC = () => {
  const [info, setInfo] = useState<PhoneRemoteInfo | null>(null)
  const [loading, setLoading] = useState(true)
  const [copied, setCopied] = useState(false)
  const [regenerating, setRegenerating] = useState(false)

  const loadInfo = async () => {
    try {
      const data = await window.bridge?.invoke<PhoneRemoteInfo>('phone:get-info')
      if (data) setInfo(data)
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void loadInfo()
    const timer = setInterval(loadInfo, 3000)
    return () => clearInterval(timer)
  }, [])

  const handleCopy = () => {
    if (!info?.url) return
    navigator.clipboard?.writeText(info.url)
    setCopied(true)
    setTimeout(() => setCopied(false), 2000)
  }

  const handleRegenerate = async () => {
    setRegenerating(true)
    try {
      const data = await window.bridge?.invoke<PhoneRemoteInfo>('phone:regenerate-token')
      if (data) setInfo(data)
    } finally {
      setRegenerating(false)
    }
  }

  if (loading && !info) {
    return (
      <div className="flex h-64 items-center justify-center text-sm text-white/40">
        Loading Phone Remote bridge…
      </div>
    )
  }

  return (
    <div className="flex flex-col gap-5 text-white/90">
      {/* Top Banner Card */}
      <div className="flex items-center justify-between p-4 rounded-2xl bg-white/[0.04] border border-white/10 backdrop-blur-xl">
        <div className="flex items-center gap-3">
          <div className="h-10 w-10 rounded-xl bg-purple-500/15 border border-purple-500/30 flex items-center justify-center text-purple-400">
            <Smartphone size={20} />
          </div>
          <div>
            <div className="flex items-center gap-2">
              <span className="font-semibold text-sm text-white">Phone Remote Approval</span>
              <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-medium bg-emerald-500/15 text-emerald-400 border border-emerald-500/25">
                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse" />
                Active on LAN
              </span>
            </div>
            <p className="text-xs text-white/50 mt-0.5">
              Approve terminal commands, git actions, and answer agent questions right from your phone.
            </p>
          </div>
        </div>

        <button
          type="button"
          onClick={handleRegenerate}
          disabled={regenerating}
          title="Regenerate Pairing Token"
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] text-xs font-medium text-white/75 transition-colors cursor-pointer"
        >
          <RotateCw size={13} className={regenerating ? 'animate-spin' : ''} />
          <span>Reset Token</span>
        </button>
      </div>

      {/* QR Code and Pairing Section */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {/* Left: QR Code */}
        <div className="flex flex-col items-center justify-center p-6 rounded-2xl bg-white/[0.03] border border-white/08 text-center">
          <div className="p-3 bg-white rounded-2xl shadow-2xl mb-3">
            {info?.qrDataUrl ? (
              <img
                src={info.qrDataUrl}
                alt="Scan to pair phone"
                className="w-44 h-44 rounded-lg block"
              />
            ) : (
              <div className="w-44 h-44 bg-zinc-100 flex items-center justify-center text-zinc-400 text-xs">
                Generating QR…
              </div>
            )}
          </div>
          <span className="text-xs font-semibold text-white/80">Scan with Phone Camera</span>
          <span className="text-[11px] text-white/40 mt-0.5">
            Works instantly in mobile Safari & Chrome
          </span>
        </div>

        {/* Right: Info & Controls */}
        <div className="flex flex-col justify-between p-5 rounded-2xl bg-white/[0.03] border border-white/08">
          <div className="flex flex-col gap-3">
            <span className="text-xs font-semibold text-white/50 uppercase tracking-wider">
              Pairing Address
            </span>

            <div className="flex items-center gap-2 p-2.5 rounded-xl bg-black/40 border border-white/10">
              <span className="font-mono text-xs text-white/80 truncate select-all flex-1">
                {info?.url ?? 'Waiting for network…'}
              </span>
              <button
                type="button"
                onClick={handleCopy}
                className="p-1.5 rounded-lg bg-white/10 hover:bg-white/20 text-white/70 hover:text-white transition-colors cursor-pointer shrink-0"
                title="Copy link"
              >
                {copied ? <Check size={14} className="text-emerald-400" /> : <Copy size={14} />}
              </button>
            </div>

            <div className="flex flex-col gap-2 mt-1">
              <div className="flex items-center gap-2 text-xs text-white/60">
                <Wifi size={13} className="text-blue-400 shrink-0" />
                <span>Local IP: <span className="font-mono text-white/80">{info?.ip}:{info?.port}</span></span>
              </div>
              <div className="flex items-center gap-2 text-xs text-white/60">
                <ShieldCheck size={13} className="text-emerald-400 shrink-0" />
                <span>Secure token authentication</span>
              </div>
            </div>
          </div>

          <div className="pt-3 border-t border-white/[0.06] mt-4 flex items-center justify-between text-xs text-white/45">
            <span>Connected Devices</span>
            <span className="font-semibold text-white/75">
              {info?.clientCount ? `${info.clientCount} Phone(s) Connected` : '0 Phones Paired'}
            </span>
          </div>
        </div>
      </div>
    </div>
  )
}
