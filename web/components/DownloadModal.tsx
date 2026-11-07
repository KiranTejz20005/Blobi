import React, { useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { X, CheckCircle2, ShieldCheck, Download, Sparkles } from 'lucide-react';
import { WindowsLogo } from './WindowsLogo';
import { BlobiAvatar } from './BlobiAvatar';

interface DownloadModalProps {
  isOpen: boolean;
  onClose: () => void;
}

export const DownloadModal: React.FC<DownloadModalProps> = ({ isOpen, onClose }) => {
  const [downloadStarted, setDownloadStarted] = useState(false);

  const handleDownload = async () => {
    setDownloadStarted(true);
    try {
      const res = await fetch('https://api.github.com/repos/KiranTejz20005/NotchForYou/releases/latest');
      if (!res.ok) throw new Error(`GitHub releases ${res.status}`);
      const data = (await res.json()) as { assets?: Array<{ name: string; browser_download_url: string }> };
      const asset =
        data.assets?.find((a) => /\.exe$/i.test(a.name) && /setup/i.test(a.name)) ??
        data.assets?.find((a) => /\.exe$/i.test(a.name));
      if (!asset?.browser_download_url) throw new Error('No Setup .exe on latest release');
      window.location.assign(asset.browser_download_url);
    } catch {
      window.open('https://github.com/KiranTejz20005/NotchForYou/releases/latest', '_blank', 'noopener,noreferrer');
    }
  };

  return (
    <AnimatePresence>
      {isOpen && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.2 }}
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-md"
          onClick={onClose}
        >
          {/* Dialog Container */}
          <motion.div
            initial={{ opacity: 0, scale: 0.94, y: 16 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95, y: 12 }}
            transition={{ type: 'spring', stiffness: 450, damping: 32 }}
            onClick={(e) => e.stopPropagation()}
            className="relative w-full max-w-md bg-white rounded-3xl shadow-2xl border border-zinc-200/90 p-6 sm:p-8 overflow-hidden z-10 text-center"
          >
            {/* Close Button */}
            <motion.button
              whileTap={{ scale: 0.92 }}
              onClick={onClose}
              className="absolute right-4 top-4 p-2 rounded-full text-zinc-400 hover:text-zinc-700 hover:bg-zinc-100 transition cursor-pointer"
              aria-label="Close dialog"
            >
              <X className="w-5 h-5" />
            </motion.button>

            {/* App Icon */}
            <div className="relative inline-block mb-4">
              <div className="w-16 h-16 sm:w-20 sm:h-20 flex items-center justify-center mx-auto">
                <BlobiAvatar size="xl" />
              </div>
              <div className="absolute -bottom-1 -right-1 w-6 h-6 rounded-full bg-emerald-500 text-white flex items-center justify-center text-xs shadow-sm">
                <CheckCircle2 className="w-4 h-4" />
              </div>
            </div>

            {/* Title */}
            <h3 className="text-2xl font-bold text-zinc-950 mb-1 tracking-tight">
              Meet Blobi.
            </h3>
            <p className="text-zinc-500 text-xs sm:text-sm mb-6 max-w-xs mx-auto">
              Your Dynamic Island for Windows. Music, focus, AI companions, and 31 widgets in one floating workspace.
            </p>

            {downloadStarted ? (
              <motion.div 
                initial={{ opacity: 0, scale: 0.97 }}
                animate={{ opacity: 1, scale: 1 }}
                className="p-4 rounded-2xl bg-blue-50 border border-blue-200 text-blue-950 mb-6 text-left"
              >
                <div className="flex items-center gap-2 font-semibold text-sm mb-1 text-blue-700">
                  <Download className="w-4 h-4 text-blue-600 animate-pulse" />
                  <span>Download Initiated!</span>
                </div>
                <div className="rounded-xl bg-white/70 border border-blue-200 p-3 mt-2 text-left space-y-2">
                  <div className="text-[10.5px] font-bold uppercase tracking-wider text-blue-800">Installation Onboarding</div>
                  <div className="text-xs text-blue-950 flex items-start gap-2">
                    <span className="w-4 h-4 rounded-full bg-blue-600 text-white flex items-center justify-center text-[10px] font-bold shrink-0 mt-0.5">1</span>
                    <span>Launch the <strong>Blobi-Setup-*.exe</strong> installer from downloads.</span>
                  </div>
                  <div className="text-xs text-blue-950 flex items-start gap-2">
                    <span className="w-4 h-4 rounded-full bg-blue-600 text-white flex items-center justify-center text-[10px] font-bold shrink-0 mt-0.5">2</span>
                    <span>Follow the 1-click installer wizard.</span>
                  </div>
                  <div className="text-xs text-blue-950 flex items-start gap-2">
                    <span className="w-4 h-4 rounded-full bg-blue-600 text-white flex items-center justify-center text-[10px] font-bold shrink-0 mt-0.5">3</span>
                    <span>Hover over the top of your screen to unveil Blobi!</span>
                  </div>
                </div>
                <p className="text-xs text-blue-800 leading-relaxed mt-2">
                  Your installer has started downloading from GitHub Releases. Run the Setup .exe to install the floating Dynamic Island on Windows 10 or 11.
                </p>
              </motion.div>
            ) : (
              <div className="p-3.5 rounded-2xl bg-zinc-50 border border-zinc-200/80 text-zinc-700 mb-6 text-xs flex items-center justify-between">
                <span className="flex items-center gap-1.5 font-medium">
                  <WindowsLogo className="w-3.5 h-3.5 fill-zinc-700" />
                  Windows 10 or Windows 11 (64-bit)
                </span>
                <span className="text-emerald-700 font-bold bg-emerald-50 px-2 py-0.5 rounded-full border border-emerald-200">
                  Latest release
                </span>
              </div>
            )}

            {/* Actions */}
            <div className="space-y-3 mb-6">
              <motion.button
                whileHover={{ scale: 1.015 }}
                whileTap={{ scale: 0.97 }}
                transition={{ type: 'spring', stiffness: 450, damping: 25 }}
                onClick={handleDownload}
                className="w-full py-3.5 px-6 rounded-full bg-black text-white font-semibold text-sm sm:text-base flex items-center justify-center gap-2.5 hover:bg-zinc-800 transition active:scale-98 shadow-md cursor-pointer"
              >
                <WindowsLogo className="w-4 h-4 fill-current" />
                <span>Download Blobi for Windows</span>
              </motion.button>

              <motion.a
                whileHover={{ scale: 1.015 }}
                whileTap={{ scale: 0.97 }}
                transition={{ type: 'spring', stiffness: 450, damping: 25 }}
                href="#pricing"
                onClick={onClose}
                className="w-full py-3 px-6 rounded-full bg-zinc-100 hover:bg-zinc-200 text-zinc-800 font-semibold text-xs sm:text-sm flex items-center justify-center gap-2 transition cursor-pointer"
              >
                <Sparkles className="w-3.5 h-3.5 text-blue-600" />
                <span>Unlock Lifetime Pro (₹99 Early-Bird)</span>
              </motion.a>
            </div>

            {/* Guarantees */}
            <div className="flex items-center justify-center gap-4 text-xs text-zinc-500 pt-4 border-t border-zinc-100">
              <span className="flex items-center gap-1">
                <ShieldCheck className="w-3.5 h-3.5 text-emerald-600" />
                100% Offline & Private
              </span>
              <span className="w-1 h-1 rounded-full bg-zinc-300" />
              <span>14-day Money-back Guarantee</span>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
