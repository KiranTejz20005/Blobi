import React, { useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { X, Mail, Send, ShieldCheck, FileText, CheckCircle2, Clock, Sparkles, Key, ExternalLink, MessageSquare } from 'lucide-react';
import { WindowsLogo } from './WindowsLogo';
import { BlobiAvatar } from './BlobiAvatar';

export type InfoModalTab = 'contact' | 'roadmap' | 'privacy' | 'terms' | 'portal';

interface InfoModalProps {
  isOpen: boolean;
  initialTab?: InfoModalTab;
  onClose: () => void;
}

export const InfoModal: React.FC<InfoModalProps> = ({
  isOpen,
  initialTab = 'contact',
  onClose,
}) => {
  const [activeTab, setActiveTab] = useState<InfoModalTab>(initialTab);
  const [contactSubmitted, setContactSubmitted] = useState(false);
  const [contactEmail, setContactEmail] = useState('');
  const [contactMessage, setContactMessage] = useState('');
  const [lookupKey, setLookupKey] = useState('');
  const [lookupSuccess, setLookupSuccess] = useState(false);

  // Sync tab if initialTab changes when opening
  React.useEffect(() => {
    if (isOpen) {
      setActiveTab(initialTab);
      setContactSubmitted(false);
      setLookupSuccess(false);
    }
  }, [isOpen, initialTab]);

  const handleContactSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (contactEmail && contactMessage) {
      setContactSubmitted(true);
    }
  };

  const handleLookup = (e: React.FormEvent) => {
    e.preventDefault();
    if (lookupKey) {
      setLookupSuccess(true);
    }
  };

  const tabs: { id: InfoModalTab; label: string }[] = [
    { id: 'contact', label: 'Contact' },
    { id: 'roadmap', label: 'Roadmap' },
    { id: 'privacy', label: 'Privacy Policy' },
    { id: 'terms', label: 'Terms of Service' },
    { id: 'portal', label: 'Customer Portal' },
  ];

  return (
    <AnimatePresence>
      {isOpen && (
        <motion.div 
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.2 }}
          className="fixed inset-0 z-50 flex items-center justify-center p-4 sm:p-6 bg-black/75 backdrop-blur-md"
          onClick={onClose}
          role="dialog"
          aria-modal="true"
        >
          <motion.div 
            initial={{ opacity: 0, scale: 0.95, y: 16 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: 12 }}
            transition={{ type: 'spring', stiffness: 450, damping: 32 }}
            className="relative w-full max-w-3xl max-h-[90vh] bg-zinc-950 border border-zinc-800 rounded-3xl shadow-2xl flex flex-col overflow-hidden text-zinc-100"
            onClick={(e) => e.stopPropagation()}
          >
            {/* Header with Fluid Animated Sliding Tabs */}
            <div className="flex items-center justify-between px-6 py-4 border-b border-zinc-800 bg-zinc-900/60">
              <div className="flex items-center gap-1.5 overflow-x-auto py-1 scrollbar-none">
                {tabs.map((tab) => {
                  const isActive = activeTab === tab.id;
                  return (
                    <button
                      key={tab.id}
                      onClick={() => setActiveTab(tab.id)}
                      className={`relative px-3.5 py-1.5 rounded-lg text-xs sm:text-sm font-medium transition-colors cursor-pointer select-none ${
                        isActive ? 'text-black font-semibold' : 'text-zinc-400 hover:text-white'
                      }`}
                    >
                      {isActive && (
                        <motion.div
                          layoutId="info-modal-active-tab"
                          className="absolute inset-0 bg-white rounded-lg shadow-xs"
                          transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                        />
                      )}
                      <span className="relative z-10">{tab.label}</span>
                    </button>
                  );
                })}
              </div>

              <motion.button
                whileTap={{ scale: 0.92 }}
                onClick={onClose}
                className="p-2 rounded-xl text-zinc-400 hover:text-white hover:bg-zinc-800 transition shrink-0 ml-2 cursor-pointer"
                aria-label="Close dialog"
              >
                <X className="w-5 h-5" />
              </motion.button>
            </div>

            {/* Modal Body with Animated Tab Transitions */}
            <div className="flex-1 overflow-y-auto p-6 sm:p-8 space-y-6 text-sm text-zinc-300 leading-relaxed">
              <AnimatePresence mode="wait">
                {/* CONTACT TAB */}
                {activeTab === 'contact' && (
                  <motion.div 
                    key="contact"
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -6 }}
                    transition={{ duration: 0.18 }}
                    className="space-y-6"
                  >
                    <div>
                      <h3 className="text-xl sm:text-2xl font-bold text-white tracking-tight mb-2">
                        Get in Touch
                      </h3>
                      <p className="text-zinc-400 text-sm">
                        Have a question about Blobi, feature suggestions, or need help with your Windows license? We usually reply within 24 hours.
                      </p>
                    </div>

                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                      <div className="p-4 rounded-2xl bg-zinc-900/80 border border-zinc-800">
                        <div className="flex items-center gap-3 mb-2">
                          <div className="w-8 h-8 rounded-lg bg-blue-500/10 text-blue-400 flex items-center justify-center">
                            <Mail className="w-4 h-4" />
                          </div>
                          <span className="font-semibold text-white">Direct Support</span>
                        </div>
                        <a href="mailto:support@devezio.tech" className="text-blue-400 hover:underline text-sm">
                          support@devezio.tech
                        </a>
                        <p className="text-zinc-500 text-xs mt-1">For licensing, invoices, activations & refunds</p>
                      </div>

                      <div className="p-4 rounded-2xl bg-zinc-900/80 border border-zinc-800">
                        <div className="flex items-center gap-3 mb-2">
                          <div className="w-8 h-8 rounded-lg bg-emerald-500/10 text-emerald-400 flex items-center justify-center">
                            <MessageSquare className="w-4 h-4" />
                          </div>
                          <span className="font-semibold text-white">Engineering</span>
                        </div>
                        <span className="text-zinc-300 text-sm">Devezio Tech</span>
                        <p className="text-zinc-500 text-xs mt-1">Windows desktop architecture team</p>
                      </div>
                    </div>

                    {contactSubmitted ? (
                      <div className="p-6 rounded-2xl bg-emerald-950/40 border border-emerald-800/60 text-center space-y-2">
                        <div className="w-10 h-10 rounded-full bg-emerald-500/20 text-emerald-400 flex items-center justify-center mx-auto">
                          <CheckCircle2 className="w-6 h-6" />
                        </div>
                        <h4 className="text-base font-semibold text-white">Message Sent!</h4>
                        <p className="text-xs text-zinc-300">
                          Thank you for reaching out. We will respond to <strong className="text-white">{contactEmail}</strong> shortly.
                        </p>
                      </div>
                    ) : (
                      <form onSubmit={handleContactSubmit} className="space-y-4 pt-2">
                        <div>
                          <label className="block text-xs font-semibold uppercase tracking-wider text-zinc-400 mb-1.5">
                            Your Email
                          </label>
                          <input
                            type="email"
                            required
                            value={contactEmail}
                            onChange={(e) => setContactEmail(e.target.value)}
                            placeholder="you@example.com"
                            className="w-full px-4 py-2.5 rounded-xl bg-zinc-900 border border-zinc-800 text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500 text-sm"
                          />
                        </div>

                        <div>
                          <label className="block text-xs font-semibold uppercase tracking-wider text-zinc-400 mb-1.5">
                            Message
                          </label>
                          <textarea
                            required
                            rows={4}
                            value={contactMessage}
                            onChange={(e) => setContactMessage(e.target.value)}
                            placeholder="How can we help with Blobi for Windows?"
                            className="w-full px-4 py-2.5 rounded-xl bg-zinc-900 border border-zinc-800 text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500 text-sm resize-none"
                          />
                        </div>

                        <motion.button
                          whileHover={{ scale: 1.015 }}
                          whileTap={{ scale: 0.97 }}
                          type="submit"
                          className="inline-flex items-center justify-center gap-2 px-6 py-2.5 rounded-xl bg-white text-black font-semibold text-sm hover:bg-zinc-200 transition cursor-pointer"
                        >
                          <Send className="w-4 h-4" />
                          <span>Send Message</span>
                        </motion.button>
                      </form>
                    )}
                  </motion.div>
                )}

                {/* ROADMAP TAB */}
                {activeTab === 'roadmap' && (
                  <motion.div 
                    key="roadmap"
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -6 }}
                    transition={{ duration: 0.18 }}
                    className="space-y-6"
                  >
                    <div>
                      <div className="inline-flex items-center gap-2 px-2.5 py-1 rounded-full bg-blue-500/10 text-blue-400 text-xs font-semibold border border-blue-500/20 mb-3">
                        <Sparkles className="w-3.5 h-3.5" />
                        <span>Blobi Windows Release Roadmap</span>
                      </div>
                      <h3 className="text-xl sm:text-2xl font-bold text-white tracking-tight mb-2">
                        What we are building for Windows
                      </h3>
                      <p className="text-zinc-400 text-sm">
                        Blobi is actively maintained and evolved. All updates are included for lifetime license holders.
                      </p>
                    </div>

                    {/* Shipped */}
                    <div className="p-4 rounded-2xl bg-zinc-900/60 border border-zinc-800 space-y-3">
                      <div className="flex items-center justify-between">
                        <span className="font-semibold text-white flex items-center gap-2 text-sm">
                          <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                          v1.0 Released (Dynamic Island Core)
                        </span>
                        <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                          Shipped
                        </span>
                      </div>
                      <ul className="text-xs text-zinc-400 space-y-1.5 pl-6 list-disc">
                        <li>Floating Dynamic Island notch with WinUI native animations</li>
                        <li>Spotify & Windows Media Session controls with playback scrubber</li>
                        <li>Pomodoro Focus timer with task complication & DND integration</li>
                        <li>Essential 31 desktop widgets (Clock, Calculator, Notes, Hardware)</li>
                        <li>Fullscreen auto-hide & GPU rendering throttle for gaming</li>
                      </ul>
                    </div>

                    {/* In Progress */}
                    <div className="p-4 rounded-2xl bg-zinc-900/60 border border-zinc-800 space-y-3">
                      <div className="flex items-center justify-between">
                        <span className="font-semibold text-white flex items-center gap-2 text-sm">
                          <Clock className="w-4 h-4 text-blue-400" />
                          v1.1 In Progress (Satellites & LRCLIB Lyrics)
                        </span>
                        <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-blue-500/10 text-blue-400 border border-blue-500/20">
                          Q4 2026
                        </span>
                      </div>
                      <ul className="text-xs text-zinc-400 space-y-1.5 pl-6 list-disc">
                        <li>Dual Satellite Islands for detached multitasking capsules</li>
                        <li>Line-by-line synchronized lyrics powered by LRCLIB API</li>
                        <li>Live Frosted Glass Acrylic blur theme with real-time wallpaper reflection</li>
                      </ul>
                    </div>

                    {/* Planned */}
                    <div className="p-4 rounded-2xl bg-zinc-900/60 border border-zinc-800 space-y-3">
                      <div className="flex items-center justify-between">
                        <span className="font-semibold text-white flex items-center gap-2 text-sm">
                          <Sparkles className="w-4 h-4 text-purple-400" />
                          v1.2 Planned (AI Agent Telemetry)
                        </span>
                        <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-purple-500/10 text-purple-400 border border-purple-500/20">
                          Planned
                        </span>
                      </div>
                      <ul className="text-xs text-zinc-400 space-y-1.5 pl-6 list-disc">
                        <li>Autonomous coding agent hooks for Claude Code, Cursor, and Codex</li>
                        <li>Thinking orb animations and real-time token telemetry counters</li>
                        <li>Custom hotkey presets (Win+Shift+V / Win+Alt+Space)</li>
                      </ul>
                    </div>
                  </motion.div>
                )}

                {/* PRIVACY POLICY TAB */}
                {activeTab === 'privacy' && (
                  <motion.div 
                    key="privacy"
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -6 }}
                    transition={{ duration: 0.18 }}
                    className="space-y-5"
                  >
                    <div className="flex items-center gap-3 mb-2">
                      <div className="w-9 h-9 rounded-xl bg-emerald-500/10 text-emerald-400 flex items-center justify-center">
                        <ShieldCheck className="w-5 h-5" />
                      </div>
                      <div>
                        <h3 className="text-xl sm:text-2xl font-bold text-white tracking-tight">
                          Privacy Policy
                        </h3>
                        <span className="text-xs text-zinc-500">Effective Date: 2026 | Local-First Architecture</span>
                      </div>
                    </div>

                    <div className="p-4 rounded-xl bg-emerald-950/20 border border-emerald-800/40 text-emerald-300 text-xs leading-relaxed">
                      <strong>Core Guarantee:</strong> Blobi operates on a strict local-first privacy architecture with zero telemetry. Your tasks, Pomodoro sessions, shelf files, and widget configurations never leave your Windows PC.
                    </div>

                    <div className="space-y-3 text-xs sm:text-sm text-zinc-300">
                      <h4 className="text-sm font-semibold text-white">1. Local Storage Only</h4>
                      <p>
                        All widget settings, focus sessions, and shelf files reside exclusively in your local Windows %APPDATA%\Blobi directory. No tracking scripts, keyloggers, or remote profiling software are installed.
                      </p>

                      <h4 className="text-sm font-semibold text-white">2. Explicit Network Opt-Ins</h4>
                      <p>
                        Features that require network calls (such as LRCLIB lyric lookups or weather reports) only query public APIs when explicitly enabled, transmitting solely the requested song title or geographic coordinates.
                      </p>

                      <h4 className="text-sm font-semibold text-white">3. Third-Party Payments</h4>
                      <p>
                        Payment transactions are processed securely via Dodo Payments and Stripe. We never see or store your payment card numbers.
                      </p>

                      <h4 className="text-sm font-semibold text-white">4. User Autonomy</h4>
                      <p>
                        You can reset all local settings or uninstall Blobi with a single click. Uninstalling purges all local databases and caches completely.
                      </p>
                    </div>
                  </motion.div>
                )}

                {/* TERMS OF SERVICE TAB */}
                {activeTab === 'terms' && (
                  <motion.div 
                    key="terms"
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -6 }}
                    transition={{ duration: 0.18 }}
                    className="space-y-5"
                  >
                    <div className="flex items-center gap-3 mb-2">
                      <div className="w-9 h-9 rounded-xl bg-blue-500/10 text-blue-400 flex items-center justify-center">
                        <FileText className="w-5 h-5" />
                      </div>
                      <div>
                        <h3 className="text-xl sm:text-2xl font-bold text-white tracking-tight">
                          Terms of Service
                        </h3>
                        <span className="text-xs text-zinc-500">Last updated: 2026 | Perpetual Commercial & Personal License</span>
                      </div>
                    </div>

                    <div className="space-y-3 text-xs sm:text-sm text-zinc-300">
                      <h4 className="text-sm font-semibold text-white">1. License Grant</h4>
                      <p>
                        Free Edition grants perpetual personal and commercial rights for 1 Windows PC. Purchasing Lifetime Pro grants a perpetual license to activate and run Blobi on up to 3 concurrently activated Windows PCs.
                      </p>

                      <h4 className="text-sm font-semibold text-white">2. One-Time Payment & No Recurring Fees</h4>
                      <p>
                        Lifetime Pro is not a subscription. The ₹99 early-bird purchase covers perpetual usage and all future v1.x maintenance and feature updates without recurring charges.
                      </p>

                      <h4 className="text-sm font-semibold text-white">3. 14-Day Refund Guarantee</h4>
                      <p>
                        If Blobi does not fit your workflow, email support@devezio.tech within 14 days of purchase for a 100% full refund with zero questions asked.
                      </p>

                      <h4 className="text-sm font-semibold text-white">4. Restrictions</h4>
                      <p>
                        You may not reverse-engineer, decompile, redistribute, resell, or lease license keys without explicit written permission from Devezio Tech.
                      </p>
                    </div>
                  </motion.div>
                )}

                {/* CUSTOMER PORTAL TAB */}
                {activeTab === 'portal' && (
                  <motion.div 
                    key="portal"
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -6 }}
                    transition={{ duration: 0.18 }}
                    className="space-y-6"
                  >
                    <div>
                      <h3 className="text-xl sm:text-2xl font-bold text-white tracking-tight mb-2">
                        Customer & License Portal
                      </h3>
                      <p className="text-zinc-400 text-sm">
                        Look up your license key, manage activated Windows machines, or access invoices through Dodo Payments.
                      </p>
                    </div>

                    <div className="p-5 rounded-2xl bg-zinc-900/80 border border-zinc-800 space-y-4">
                      <div className="flex items-center gap-2 text-white font-semibold text-sm">
                        <Key className="w-4 h-4 text-blue-400" />
                        <span>License Key Lookup</span>
                      </div>

                      <form onSubmit={handleLookup} className="flex flex-col sm:flex-row gap-3">
                        <input
                          type="email"
                          required
                          value={lookupKey}
                          onChange={(e) => setLookupKey(e.target.value)}
                          placeholder="Enter the email used at checkout"
                          className="flex-1 px-4 py-2.5 rounded-xl bg-zinc-950 border border-zinc-800 text-white placeholder-zinc-500 focus:outline-none focus:border-blue-500 text-sm"
                        />
                        <motion.button
                          whileHover={{ scale: 1.02 }}
                          whileTap={{ scale: 0.97 }}
                          type="submit"
                          className="px-5 py-2.5 rounded-xl bg-white text-black font-semibold text-sm hover:bg-zinc-200 transition cursor-pointer"
                        >
                          Find License
                        </motion.button>
                      </form>

                      {lookupSuccess && (
                        <div className="p-4 rounded-xl bg-blue-950/40 border border-blue-800/60 text-xs space-y-1.5 text-blue-200">
                          <p className="font-semibold text-white">License Lookup Initiated!</p>
                          <p>
                            If an active Blobi Windows license is associated with <strong>{lookupKey}</strong>, a secure magic link with your activation key and installer has been dispatched.
                          </p>
                        </div>
                      )}
                    </div>

                    <div className="p-4 rounded-2xl bg-zinc-900/40 border border-zinc-800/80 flex items-center justify-between">
                      <div>
                        <h4 className="font-semibold text-white text-sm">Manage via Dodo Payments</h4>
                        <p className="text-zinc-400 text-xs mt-0.5">View your invoices, device activations, and receipt PDFs.</p>
                      </div>
                      <motion.a
                        whileHover={{ scale: 1.02 }}
                        whileTap={{ scale: 0.97 }}
                        href="https://dodopayments.com"
                        target="_blank"
                        rel="noopener noreferrer"
                        className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-zinc-800 hover:bg-zinc-700 text-white text-xs font-semibold transition"
                      >
                        <span>Open Billing Portal</span>
                        <ExternalLink className="w-3.5 h-3.5" />
                      </motion.a>
                    </div>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>

            {/* Footer */}
            <div className="px-6 py-4 border-t border-zinc-800/80 bg-zinc-900/40 flex items-center justify-between text-xs text-zinc-500">
              <div className="flex items-center gap-2">
                <BlobiAvatar size="xs" />
                <WindowsLogo className="w-3.5 h-3.5 fill-current text-zinc-400" />
                <span className="font-medium text-zinc-300">Blobi for Windows 10 & 11</span>
              </div>
              <button
                onClick={onClose}
                className="text-zinc-400 hover:text-white transition font-medium cursor-pointer"
              >
                Close
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
