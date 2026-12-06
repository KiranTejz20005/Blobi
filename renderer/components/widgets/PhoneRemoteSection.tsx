import React, { useState, useEffect } from 'react'
import { motion, AnimatePresence } from 'motion/react'
import {
  Smartphone,
  Monitor,
  RotateCw,
  Copy,
  Check,
  ShieldCheck,
  Wifi,
  Radio,
  FolderOpen,
  ArrowUpRight,
  ArrowDownLeft,
  FileText,
  Image as ImageIcon,
  Video,
  Music,
  UploadCloud,
  ExternalLink,
  QrCode,
  Layers,
  HardDrive,
  Globe,
  Share2,
  Zap,
} from 'lucide-react'
import { body, fluid, press } from '../../lib/motion'
import type { PhoneRemoteInfo, AirDropTransfer } from '../../../shared/types/phone'

type RemoteTab = 'airdrop' | 'pairing' | 'history'

const formatBytes = (bytes: number): string => {
  if (!bytes || bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(k)), sizes.length - 1)
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`
}

export const PhoneRemoteSection: React.FC = () => {
  const [activeTab, setActiveTab] = useState<RemoteTab>('airdrop')
  const [info, setInfo] = useState<PhoneRemoteInfo | null>(null)
  const [transfers, setTransfers] = useState<AirDropTransfer[]>([])
  const [loading, setLoading] = useState(true)
  const [copied, setCopied] = useState(false)
  const [regenerating, setRegenerating] = useState(false)
  const [isDragging, setIsDragging] = useState(false)
  const [sending, setSending] = useState(false)
  const [activeFilter, setActiveFilter] = useState<'all' | 'media' | 'docs'>('all')
  const [togglingGlobal, setTogglingGlobal] = useState(false)
  const [copiedPublic, setCopiedPublic] = useState(false)

  const loadInfo = async () => {
    try {
      const data = await window.bridge?.invoke<PhoneRemoteInfo>('phone:get-info')
      if (data) setInfo(data)
    } finally {
      setLoading(false)
    }
  }

  const loadTransfers = async () => {
    try {
      const list = await window.bridge?.invoke<AirDropTransfer[]>('phone:get-transfers')
      if (list) setTransfers(list)
    } catch {}
  }

  useEffect(() => {
    void loadInfo()
    void loadTransfers()
    const timer = setInterval(() => {
      void loadInfo()
      void loadTransfers()
    }, 2800)

    const unsubscribe = window.bridge?.on('phone:file-received', () => {
      void loadTransfers()
    })

    return () => {
      clearInterval(timer)
      if (unsubscribe) unsubscribe()
    }
  }, [])

  const handleCopy = () => {
    if (!info?.url) return
    navigator.clipboard?.writeText(info.url)
    setCopied(true)
    setTimeout(() => setCopied(false), 2000)
  }

  const handleCopyPublic = () => {
    if (!info?.publicUrl) return
    navigator.clipboard?.writeText(info.publicUrl)
    setCopiedPublic(true)
    setTimeout(() => setCopiedPublic(false), 2000)
  }

  const handleToggleGlobal = async () => {
    setTogglingGlobal(true)
    try {
      const nextState = !info?.globalSharing
      const data = await window.bridge?.invoke<PhoneRemoteInfo>('phone:toggle-global-sharing', nextState)
      if (data) setInfo(data)
    } catch (err: any) {
      console.error('Failed to toggle global sharing:', err)
    } finally {
      setTogglingGlobal(false)
    }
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

  const handleSendFiles = async () => {
    try {
      setSending(true)
      const sent = await window.bridge?.invoke<AirDropTransfer[]>('phone:send-file')
      if (sent && sent.length > 0) {
        await loadTransfers()
      }
    } finally {
      setSending(false)
    }
  }

  const handleOpenDropsFolder = async () => {
    await window.bridge?.invoke('phone:open-drops-folder')
  }

  const handleOpenFile = async (filePath?: string) => {
    if (!filePath) return
    await window.bridge?.invoke('phone:open-file', filePath)
  }

  const handleShowInFolder = async (filePath?: string) => {
    if (!filePath) return
    await window.bridge?.invoke('phone:show-in-folder', filePath)
  }

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    setIsDragging(true)
  }

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    setIsDragging(false)
  }

  const handleDrop = async (e: React.DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    setIsDragging(false)

    const files = e.dataTransfer.files
    if (!files || files.length === 0) return

    const paths: string[] = []
    for (let i = 0; i < files.length; i++) {
      const file = files[i]
      const realPath = window.bridge?.pathOf ? window.bridge.pathOf(file) : (file as any).path
      if (realPath) {
        paths.push(realPath)
      }
    }

    if (paths.length > 0) {
      setSending(true)
      try {
        await window.bridge?.invoke('phone:send-file', paths)
        await loadTransfers()
      } finally {
        setSending(false)
      }
    }
  }

  const getFileIcon = (mimeType?: string) => {
    if (!mimeType) return <FileText size={16} className="text-zinc-400" />
    if (mimeType.startsWith('image/')) return <ImageIcon size={16} className="text-purple-400" />
    if (mimeType.startsWith('video/')) return <Video size={16} className="text-blue-400" />
    if (mimeType.startsWith('audio/')) return <Music size={16} className="text-pink-400" />
    return <FileText size={16} className="text-zinc-300" />
  }

  const filteredTransfers = transfers.filter((item) => {
    if (activeFilter === 'media') {
      return item.mimeType?.startsWith('image/') || item.mimeType?.startsWith('video/') || item.mimeType?.startsWith('audio/')
    }
    if (activeFilter === 'docs') {
      return !item.mimeType?.startsWith('image/') && !item.mimeType?.startsWith('video/') && !item.mimeType?.startsWith('audio/')
    }
    return true
  })

  if (loading && !info) {
    return (
      <div className="flex h-72 items-center justify-center text-sm text-white/40">
        <div className="flex flex-col items-center gap-3">
          <div className="h-8 w-8 rounded-full border-2 border-blue-500 border-t-transparent animate-spin" />
          <span>Starting Apple Continuity Bridge…</span>
        </div>
      </div>
    )
  }

  return (
    <div className="flex flex-col gap-5 text-white/90 select-none">
      {/* Apple Continuity Live Hero Banner */}
      <motion.div
        layout
        transition={body}
        className="relative overflow-hidden rounded-[26px] bg-gradient-to-b from-white/[0.07] via-white/[0.03] to-transparent p-5 border border-white/[0.12] backdrop-blur-2xl shadow-[0_16px_40px_rgba(0,0,0,0.6)]"
      >
        {/* Soft Ambient Glows */}
        <div className="pointer-events-none absolute -top-24 -left-24 h-56 w-56 rounded-full bg-blue-500/20 blur-3xl" />
        <div className="pointer-events-none absolute -bottom-24 -right-24 h-56 w-56 rounded-full bg-purple-500/15 blur-3xl" />

        <div className="relative flex flex-col md:flex-row md:items-center justify-between gap-5">
          {/* Mac / PC Node */}
          <div className="flex items-center gap-3.5">
            <div className="relative flex h-12 w-12 items-center justify-center rounded-2xl bg-gradient-to-b from-white/[0.12] to-white/[0.04] border border-white/[0.15] shadow-inner">
              <Monitor size={22} className="text-white/90" />
              <span className="absolute -bottom-1 -right-1 flex h-3 w-3">
                <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
                <span className="relative inline-flex rounded-full h-3 w-3 bg-emerald-500" />
              </span>
            </div>
            <div>
              <div className="flex items-center gap-2">
                <span className="font-bold text-[14.5px] text-white tracking-tight">PC Workstation</span>
                <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                  Online
                </span>
              </div>
              <p className="text-xs text-white/50 font-mono mt-0.5">
                {info?.ip}:{info?.port}
              </p>
            </div>
          </div>

          {/* Central Continuity Beam & Dynamic Status */}
          <div className="hidden lg:flex flex-col items-center justify-center gap-1.5 px-4 flex-1 max-w-xs">
            <div className="relative flex items-center justify-center w-full">
              <div className={`h-[2px] w-full rounded-full ${info?.globalSharing ? 'bg-gradient-to-r from-blue-400 via-indigo-500 to-emerald-400 animate-pulse' : 'bg-gradient-to-r from-emerald-500/40 via-blue-500/60 to-purple-500/40'}`} />
              <div className="absolute flex items-center justify-center h-7 w-7 rounded-full bg-black/60 border border-blue-400/40 backdrop-blur-md shadow-[0_0_15px_rgba(10,132,255,0.4)]">
                {info?.globalSharing ? (
                  <Globe size={13} className="text-emerald-400 animate-pulse" />
                ) : (
                  <Radio size={13} className="text-blue-400 animate-pulse" />
                )}
              </div>
            </div>
            <span className="text-[10px] font-semibold text-white/60 uppercase tracking-widest text-center truncate">
              {info?.globalSharing ? 'AirDrop Global Anycast Edge' : 'AirDrop Local LAN Streaming'}
            </span>
          </div>

          {/* Mobile Phone Node */}
          <div className="flex items-center justify-between md:justify-end gap-3.5">
            <div className="flex items-center gap-3">
              <div className="text-right hidden sm:block">
                <div className="flex items-center justify-end gap-1.5">
                  <span className="font-bold text-[14.5px] text-white tracking-tight">Mobile Remote</span>
                  <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-blue-500/15 text-blue-400 border border-blue-500/30">
                    {info?.clientCount ? `${info.clientCount} Active` : 'Ready'}
                  </span>
                </div>
                <p className="text-xs text-white/50 mt-0.5">
                  Dynamic Island & AirDrop
                </p>
              </div>
              <div className="relative flex h-12 w-12 items-center justify-center rounded-2xl bg-gradient-to-b from-blue-500/20 to-blue-500/05 border border-blue-400/30 shadow-inner text-blue-300">
                <Smartphone size={22} />
                <span className="absolute -top-1 -right-1 flex h-2.5 w-2.5">
                  <span className="relative inline-flex rounded-full h-2.5 w-2.5 bg-blue-400" />
                </span>
              </div>
            </div>

            <motion.button
              type="button"
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.96 }} transition={press}
              onClick={handleRegenerate}
              disabled={regenerating}
              title="Reset Pairing Token"
              className="flex items-center justify-center h-9 w-9 rounded-xl bg-white/[0.07] hover:bg-white/[0.14] border border-white/[0.1] text-white/70 hover:text-white transition-colors cursor-pointer"
            >
              <RotateCw size={14} className={regenerating ? 'animate-spin' : ''} />
            </motion.button>
          </div>
        </div>
      </motion.div>

      {/* Apple-grade Segmented Control */}
      <div className="flex items-center justify-between gap-3 p-1.5 rounded-[18px] bg-white/[0.04] border border-white/[0.08] backdrop-blur-xl">
        <div className="flex items-center gap-1 flex-1">
          <button
            type="button"
            onClick={() => setActiveTab('airdrop')}
            className={`relative flex items-center justify-center gap-2 flex-1 py-2 rounded-[13px] text-xs font-semibold transition-colors cursor-pointer outline-none ${
              activeTab === 'airdrop' ? 'text-white' : 'text-white/55 hover:text-white/85'
            }`}
          >
            {activeTab === 'airdrop' && (
              <motion.span
                layoutId="phoneRemoteTab"
                transition={body}
                className="absolute inset-0 rounded-[13px] bg-gradient-to-b from-white/[0.18] to-white/[0.08] border border-white/[0.18] shadow-[0_4px_16px_rgba(0,0,0,0.4)]"
              />
            )}
            <Radio size={13} className="relative z-10 text-blue-400" />
            <span className="relative z-10">AirDrop Transfer</span>
          </button>

          <button
            type="button"
            onClick={() => setActiveTab('pairing')}
            className={`relative flex items-center justify-center gap-2 flex-1 py-2 rounded-[13px] text-xs font-semibold transition-colors cursor-pointer outline-none ${
              activeTab === 'pairing' ? 'text-white' : 'text-white/55 hover:text-white/85'
            }`}
          >
            {activeTab === 'pairing' && (
              <motion.span
                layoutId="phoneRemoteTab"
                transition={body}
                className="absolute inset-0 rounded-[13px] bg-gradient-to-b from-white/[0.18] to-white/[0.08] border border-white/[0.18] shadow-[0_4px_16px_rgba(0,0,0,0.4)]"
              />
            )}
            <QrCode size={13} className="relative z-10 text-purple-400" />
            <span className="relative z-10">Pairing & QR</span>
          </button>

          <button
            type="button"
            onClick={() => setActiveTab('history')}
            className={`relative flex items-center justify-center gap-2 flex-1 py-2 rounded-[13px] text-xs font-semibold transition-colors cursor-pointer outline-none ${
              activeTab === 'history' ? 'text-white' : 'text-white/55 hover:text-white/85'
            }`}
          >
            {activeTab === 'history' && (
              <motion.span
                layoutId="phoneRemoteTab"
                transition={body}
                className="absolute inset-0 rounded-[13px] bg-gradient-to-b from-white/[0.18] to-white/[0.08] border border-white/[0.18] shadow-[0_4px_16px_rgba(0,0,0,0.4)]"
              />
            )}
            <Layers size={13} className="relative z-10 text-emerald-400" />
            <span className="relative z-10">Transfers ({transfers.length})</span>
          </button>
        </div>
      </div>

      {/* Tab Panels */}
      <AnimatePresence mode="wait">
        {activeTab === 'airdrop' && (
          <motion.div
            key="tab-airdrop"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={fluid}
            className="flex flex-col gap-4"
          >
            {/* Apple AirDrop Drop Target Card */}
            <div
              onDragOver={handleDragOver}
              onDragLeave={handleDragLeave}
              onDrop={handleDrop}
              className={`relative overflow-hidden rounded-[26px] p-7 border-2 border-dashed transition-all duration-300 backdrop-blur-2xl ${
                isDragging
                  ? 'border-blue-400 bg-blue-500/15 shadow-[0_0_50px_rgba(10,132,255,0.3)] scale-[1.01]'
                  : 'border-white/[0.14] hover:border-white/[0.22] bg-gradient-to-b from-white/[0.05] to-black/40'
              }`}
            >
              {/* Concentric Radar Ripple Animation */}
              <div className="pointer-events-none absolute inset-0 flex items-center justify-center overflow-hidden">
                <div className={`rounded-full border border-blue-400/20 ${isDragging ? 'h-72 w-72 animate-airdrop-pulse' : 'h-52 w-52 opacity-40'}`} />
                <div className={`rounded-full border border-blue-400/25 ${isDragging ? 'h-96 w-96 animate-airdrop-pulse [animation-delay:1.2s]' : 'h-72 w-72 opacity-25'}`} />
              </div>

              <div className="relative flex flex-col items-center text-center gap-3">
                <motion.div
                  whileHover={{ scale: 1.08 }}
                  whileTap={{ scale: 0.96 }} transition={press}
                  className="flex h-16 w-16 items-center justify-center rounded-3xl bg-gradient-to-b from-blue-500 to-blue-600 text-white shadow-[0_12px_30px_rgba(10,132,255,0.45)] border border-blue-400/40"
                >
                  <UploadCloud size={30} className={isDragging ? 'animate-bounce' : ''} />
                </motion.div>

                <div>
                  <h3 className="text-base font-bold text-white tracking-tight">
                    {isDragging ? 'Drop to Immediately AirDrop to Phone' : 'AirDrop Photos, 4K Videos & Files'}
                  </h3>
                  <p className="text-xs text-white/50 max-w-sm mt-1">
                    Drag and drop any file directly here, or use the buttons below. Multi-gigabyte media streams instantly over Wi-Fi without size limits.
                  </p>
                </div>

                <div className="flex flex-wrap items-center justify-center gap-3 mt-2">
                  <motion.button
                    type="button"
                    whileHover={{ scale: 1.04 }}
                    whileTap={{ scale: 0.96 }} transition={press}
                    onClick={handleSendFiles}
                    disabled={sending}
                    className="flex items-center gap-2 px-5 py-2.5 rounded-full bg-gradient-to-r from-blue-500 to-blue-600 hover:from-blue-400 hover:to-blue-500 text-xs font-bold text-white shadow-lg shadow-blue-500/35 transition-all cursor-pointer"
                  >
                    <UploadCloud size={14} className={sending ? 'animate-spin' : ''} />
                    <span>{sending ? 'Streaming File…' : 'Browse & Send Files'}</span>
                  </motion.button>

                  <motion.button
                    type="button"
                    whileHover={{ scale: 1.04 }}
                    whileTap={{ scale: 0.96 }} transition={press}
                    onClick={handleOpenDropsFolder}
                    className="flex items-center gap-2 px-4 py-2.5 rounded-full bg-white/[0.08] hover:bg-white/[0.14] border border-white/[0.14] text-xs font-semibold text-white/85 transition-colors cursor-pointer"
                  >
                    <FolderOpen size={14} />
                    <span>Open Drops Folder</span>
                  </motion.button>
                </div>
              </div>
            </div>

            {/* Active Streaming File Shimmer Progress */}
            {sending && (
              <motion.div
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: 'auto' }}
                exit={{ opacity: 0, height: 0 }}
                className="overflow-hidden rounded-2xl bg-black/50 border border-blue-500/30 p-4 shadow-xl"
              >
                <div className="flex items-center justify-between text-xs mb-2">
                  <span className="font-semibold text-white">Streaming Outbound AirDrop…</span>
                  <span className="text-blue-400 font-mono animate-pulse">High-Speed Wi-Fi</span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-white/10">
                  <div className="h-full w-full rounded-full bg-gradient-to-r from-blue-500 via-emerald-400 to-blue-500 animate-airdrop-shimmer" />
                </div>
              </motion.div>
            )}

            {/* Recent Quick Transfers Strip */}
            {transfers.length > 0 && (
              <div className="flex flex-col gap-2.5 mt-2">
                <div className="flex items-center justify-between text-xs text-white/50 px-1 font-semibold uppercase tracking-wider">
                  <span>Recent AirDrops</span>
                  <button
                    type="button"
                    onClick={() => setActiveTab('history')}
                    className="text-blue-400 hover:text-blue-300 transition-colors cursor-pointer lowercase first-letter:uppercase"
                  >
                    View all ({transfers.length}) →
                  </button>
                </div>

                <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
                  {transfers.slice(0, 4).map((item) => {
                    const isFromPhone = item.sender === 'mobile'
                    return (
                      <div
                        key={item.id}
                        className="flex items-center justify-between p-3 rounded-2xl bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.08] transition-all"
                      >
                        <div className="flex items-center gap-3 min-w-0 pr-2">
                          <div className="h-9 w-9 rounded-xl bg-white/[0.07] flex items-center justify-center shrink-0">
                            {getFileIcon(item.mimeType)}
                          </div>
                          <div className="flex flex-col min-w-0">
                            <span className="text-xs font-semibold text-white truncate" title={item.name}>
                              {item.name}
                            </span>
                            <div className="flex items-center gap-1.5 text-[10px] text-white/45">
                              <span>{formatBytes(item.size)}</span>
                              <span>•</span>
                              <span className={isFromPhone ? 'text-emerald-400' : 'text-blue-400'}>
                                {isFromPhone ? 'Received' : 'Sent'}
                              </span>
                            </div>
                          </div>
                        </div>

                        {item.filePath && (
                          <div className="flex items-center gap-1">
                            <button
                              type="button"
                              onClick={() => handleOpenFile(item.filePath)}
                              className="px-2.5 py-1 rounded-lg bg-white/[0.08] hover:bg-white/[0.16] text-[11px] font-semibold text-white transition-colors cursor-pointer"
                            >
                              Open
                            </button>
                            <button
                              type="button"
                              onClick={() => handleShowInFolder(item.filePath)}
                              className="p-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] text-white/60 hover:text-white transition-colors cursor-pointer"
                              title="Show in Explorer"
                            >
                              <ExternalLink size={12} />
                            </button>
                          </div>
                        )}
                      </div>
                    )
                  })}
                </div>
              </div>
            )}
          </motion.div>
        )}

        {activeTab === 'pairing' && (
          <motion.div
            key="tab-pairing"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={fluid}
            className="flex flex-col gap-4"
          >
            {/* Global Sharing (Public Tunnel) Toggle Banner */}
            <div className="p-5 rounded-[24px] bg-gradient-to-r from-blue-500/10 via-indigo-500/10 to-purple-500/10 border border-blue-400/25 backdrop-blur-2xl">
              <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
                <div className="flex items-center gap-3.5">
                  <div
                    className={`flex h-11 w-11 items-center justify-center rounded-2xl border transition-all ${
                      info?.globalSharing
                        ? 'bg-gradient-to-tr from-blue-500 to-indigo-600 text-white border-blue-400/40 shadow-[0_0_20px_rgba(10,132,255,0.4)]'
                        : 'bg-white/[0.06] border-white/10 text-white/50'
                    }`}
                  >
                    <Globe size={22} className={info?.globalSharing ? 'animate-pulse' : ''} />
                  </div>
                  <div>
                    <div className="flex items-center gap-2">
                      <h4 className="text-sm font-bold text-white tracking-tight">Global AirDrop & Public Tunnel</h4>
                      {info?.globalSharing ? (
                        <span className="flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-500/20 text-emerald-400 border border-emerald-500/30">
                          <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse" />
                          Cloudflare Anycast Active
                        </span>
                      ) : (
                        <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-white/10 text-white/50">
                          Local Wi-Fi Only
                        </span>
                      )}
                    </div>
                    <p className="text-xs text-white/55 mt-0.5 max-w-xl">
                      Share files with friends anywhere in the world (1,000+ km away) over high-speed HTTPS. Zero router configuration or port forwarding needed.
                    </p>
                  </div>
                </div>

                <div className="flex items-center gap-3 shrink-0">
                  {togglingGlobal && (
                    <span className="text-[11px] text-blue-300 font-medium animate-pulse">
                      Configuring edge tunnel…
                    </span>
                  )}
                  <button
                    type="button"
                    onClick={handleToggleGlobal}
                    disabled={togglingGlobal}
                    className={`relative inline-flex h-7 w-13 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-colors duration-200 ease-in-out focus:outline-none ${
                      info?.globalSharing ? 'bg-blue-500' : 'bg-white/20'
                    }`}
                  >
                    <span
                      aria-hidden="true"
                      className={`pointer-events-none inline-block h-6 w-6 transform rounded-full bg-white shadow-lg ring-0 transition duration-200 ease-in-out ${
                        info?.globalSharing ? 'translate-x-6' : 'translate-x-0'
                      }`}
                    />
                  </button>
                </div>
              </div>

              {/* Active Public Tunnel URL Card */}
              {info?.globalSharing && info.publicUrl && (
                <motion.div
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: 'auto' }}
                  className="mt-4 pt-4 border-t border-white/[0.08] flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3"
                >
                  <div className="flex items-center gap-2 px-3 py-2 rounded-xl bg-black/60 border border-blue-500/30 flex-1 min-w-0">
                    <Globe size={14} className="text-blue-400 shrink-0" />
                    <span className="font-mono text-xs text-white/90 truncate select-all flex-1">
                      {info.publicUrl}
                    </span>
                  </div>
                  <motion.button
                    type="button"
                    whileTap={{ scale: 0.96 }} transition={press}
                    onClick={handleCopyPublic}
                    className="flex items-center justify-center gap-1.5 px-4 py-2 rounded-xl bg-gradient-to-r from-blue-500 to-indigo-600 hover:from-blue-600 hover:to-indigo-700 text-xs font-semibold text-white shadow-md transition-all cursor-pointer shrink-0"
                  >
                    {copiedPublic ? <Check size={14} className="text-white" /> : <Share2 size={14} />}
                    <span>{copiedPublic ? 'Copied Public Link!' : 'Copy Link for Friend'}</span>
                  </motion.button>
                </motion.div>
              )}
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              {/* High-Contrast QR Code Card */}
              <div className="flex flex-col items-center justify-center p-6 rounded-[26px] bg-gradient-to-b from-white/[0.06] to-white/[0.02] border border-white/[0.1] backdrop-blur-2xl text-center">
                <div className="relative p-3.5 bg-white rounded-3xl shadow-[0_12px_40px_rgba(0,0,0,0.8)] mb-3">
                  {info?.globalSharing && info?.publicQrDataUrl ? (
                    <img
                      src={info.publicQrDataUrl}
                      alt="Scan global pairing QR code"
                      className="w-44 h-44 rounded-2xl block"
                    />
                  ) : info?.qrDataUrl ? (
                    <img
                      src={info.qrDataUrl}
                      alt="Scan pairing QR code"
                      className="w-44 h-44 rounded-2xl block"
                    />
                  ) : (
                    <div className="w-44 h-44 bg-zinc-100 flex items-center justify-center text-zinc-400 text-xs">
                      Generating QR…
                    </div>
                  )}
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="text-xs font-bold text-white">Scan with Camera</span>
                  {info?.globalSharing && (
                    <span className="px-1.5 py-0.2 rounded-full text-[9px] font-bold bg-blue-500/20 text-blue-400">
                      Worldwide
                    </span>
                  )}
                </div>
                <span className="text-[11px] text-white/45 mt-0.5">
                  {info?.globalSharing
                    ? 'Works on cellular 4G/5G or any Wi-Fi anywhere in the world'
                    : 'Instant local pairing • Connect devices on the same Wi-Fi'}
                </span>
              </div>

              {/* Network & Pairing Address Controls */}
              <div className="flex flex-col justify-between p-6 rounded-[26px] bg-gradient-to-b from-white/[0.06] to-white/[0.02] border border-white/[0.1] backdrop-blur-2xl">
                <div className="flex flex-col gap-3">
                  <span className="text-xs font-bold text-white/50 uppercase tracking-wider">
                    {info?.globalSharing ? 'Global Public Edge URL' : 'Direct LAN Pairing URL'}
                  </span>

                  <div className="flex items-center gap-2 p-2.5 rounded-2xl bg-black/50 border border-white/[0.12]">
                    <span className="font-mono text-xs text-white/85 truncate select-all flex-1 pl-1">
                      {info?.globalSharing && info?.publicUrl ? info.publicUrl : (info?.url ?? 'Waiting for network…')}
                    </span>
                    <motion.button
                      type="button"
                      whileTap={{ scale: 0.96 }} transition={press}
                      onClick={info?.globalSharing && info?.publicUrl ? handleCopyPublic : handleCopy}
                      className="p-2 rounded-xl bg-white/10 hover:bg-white/20 text-white/70 hover:text-white transition-colors cursor-pointer shrink-0"
                      title="Copy Link"
                    >
                      {(info?.globalSharing ? copiedPublic : copied) ? <Check size={14} className="text-emerald-400" /> : <Copy size={14} />}
                    </motion.button>
                  </div>

                  <div className="flex flex-col gap-2.5 mt-2">
                    {info?.globalSharing ? (
                      <>
                        <div className="flex items-center gap-2 text-xs text-white/70">
                          <Globe size={14} className="text-emerald-400 shrink-0" />
                          <span>Routing: <strong className="text-white/95">Cloudflare Anycast Edge Network</strong></span>
                        </div>
                        <div className="flex items-center gap-2 text-xs text-white/70">
                          <ShieldCheck size={14} className="text-blue-400 shrink-0" />
                          <span>End-to-end encrypted TLS 1.3 tunnel</span>
                        </div>
                        <div className="flex items-center gap-2 text-xs text-white/70">
                          <Zap size={14} className="text-amber-400 shrink-0" />
                          <span>Gigabit streaming transfers worldwide</span>
                        </div>
                      </>
                    ) : (
                      <>
                        <div className="flex items-center gap-2 text-xs text-white/60">
                          <Wifi size={14} className="text-blue-400 shrink-0" />
                          <span>Local IPv4: <strong className="font-mono text-white/90">{info?.ip}:{info?.port}</strong></span>
                        </div>
                        <div className="flex items-center gap-2 text-xs text-white/60">
                          <ShieldCheck size={14} className="text-emerald-400 shrink-0" />
                          <span>Cryptographic token handshake verification</span>
                        </div>
                        <div className="flex items-center gap-2 text-xs text-white/60">
                          <HardDrive size={14} className="text-purple-400 shrink-0" />
                          <span>Zero Internet dependency · Pure Wi-Fi local bridge</span>
                        </div>
                      </>
                    )}
                  </div>
                </div>

                <div className="pt-4 border-t border-white/[0.08] mt-4 flex items-center justify-between text-xs text-white/50">
                  <span>Active Connected Devices</span>
                  <span className="font-bold text-emerald-400">
                    {info?.clientCount ? `${info.clientCount} Phone(s) Online` : '0 Phones Paired'}
                  </span>
                </div>
              </div>
            </div>
          </motion.div>
        )}

        {activeTab === 'history' && (
          <motion.div
            key="tab-history"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={fluid}
            className="flex flex-col gap-3 rounded-[26px] bg-gradient-to-b from-white/[0.06] to-white/[0.02] border border-white/[0.1] p-5 backdrop-blur-2xl"
          >
            {/* History Header & Category Filters */}
            <div className="flex items-center justify-between gap-3">
              <span className="text-xs font-bold text-white/60 uppercase tracking-wider">
                All Transferred Items ({filteredTransfers.length})
              </span>

              <div className="flex items-center gap-1 bg-white/[0.05] p-1 rounded-xl border border-white/[0.08]">
                <button
                  type="button"
                  onClick={() => setActiveFilter('all')}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold transition-colors cursor-pointer ${
                    activeFilter === 'all' ? 'bg-white/20 text-white' : 'text-white/50 hover:text-white'
                  }`}
                >
                  All
                </button>
                <button
                  type="button"
                  onClick={() => setActiveFilter('media')}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold transition-colors cursor-pointer ${
                    activeFilter === 'media' ? 'bg-white/20 text-white' : 'text-white/50 hover:text-white'
                  }`}
                >
                  Photos & Videos
                </button>
                <button
                  type="button"
                  onClick={() => setActiveFilter('docs')}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold transition-colors cursor-pointer ${
                    activeFilter === 'docs' ? 'bg-white/20 text-white' : 'text-white/50 hover:text-white'
                  }`}
                >
                  Documents
                </button>
              </div>
            </div>

            {filteredTransfers.length === 0 ? (
              <div className="py-12 text-center rounded-2xl bg-black/20 border border-white/[0.05] text-xs text-white/40">
                No items match this filter. Send photos, videos or documents from PC or Mobile to see them here.
              </div>
            ) : (
              <div className="flex flex-col gap-2 max-h-80 overflow-y-auto pr-1">
                {filteredTransfers.map((item) => {
                  const isFromPhone = item.sender === 'mobile'
                  return (
                    <motion.div
                      key={item.id}
                      layout
                      initial={{ opacity: 0, y: 4 }}
                      animate={{ opacity: 1, y: 0 }}
                      className="flex items-center justify-between p-3 rounded-2xl bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] transition-all"
                    >
                      <div className="flex items-center gap-3 min-w-0 pr-3">
                        <div className="h-10 w-10 rounded-2xl bg-white/[0.08] flex items-center justify-center shrink-0">
                          {getFileIcon(item.mimeType)}
                        </div>
                        <div className="flex flex-col min-w-0">
                          <span className="text-xs font-bold text-white truncate" title={item.name}>
                            {item.name}
                          </span>
                          <div className="flex items-center gap-2 text-[10.5px] text-white/45 mt-0.5">
                            <span>{formatBytes(item.size)}</span>
                            <span>•</span>
                            <span className="inline-flex items-center gap-1 font-medium">
                              {isFromPhone ? (
                                <>
                                  <ArrowDownLeft size={11} className="text-emerald-400" />
                                  <span className="text-emerald-400">From Phone</span>
                                </>
                              ) : (
                                <>
                                  <ArrowUpRight size={11} className="text-blue-400" />
                                  <span className="text-blue-400">Sent to Phone</span>
                                </>
                              )}
                            </span>
                            <span>•</span>
                            <span>{new Date(item.timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
                          </div>
                        </div>
                      </div>

                      {item.filePath && (
                        <div className="flex items-center gap-1.5 shrink-0">
                          <motion.button
                            type="button"
                            whileTap={{ scale: 0.96 }} transition={press}
                            onClick={() => handleOpenFile(item.filePath)}
                            className="px-3 py-1.5 rounded-xl bg-white/[0.1] hover:bg-white/[0.18] text-xs font-semibold text-white transition-colors cursor-pointer"
                          >
                            Open
                          </motion.button>
                          <motion.button
                            type="button"
                            whileTap={{ scale: 0.96 }} transition={press}
                            onClick={() => handleShowInFolder(item.filePath)}
                            className="p-2 rounded-xl bg-white/[0.07] hover:bg-white/[0.14] text-white/70 hover:text-white transition-colors cursor-pointer"
                            title="Reveal in Explorer"
                          >
                            <ExternalLink size={13} />
                          </motion.button>
                        </div>
                      )}
                    </motion.div>
                  )
                })}
              </div>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
