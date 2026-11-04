import React, { useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { Menu, X } from 'lucide-react';
import { WindowsLogo } from './WindowsLogo';
import { BlobiAvatar } from './BlobiAvatar';
import { InfoModalTab } from './InfoModal';

interface NavbarProps {
  onDownloadClick: () => void;
  onOpenInfoModal?: (tab: InfoModalTab) => void;
}

export const Navbar: React.FC<NavbarProps> = ({ onDownloadClick, onOpenInfoModal }) => {
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

  return (
    <>
      {/* Navbar Container docked flush to top */}
      <header className="fixed top-0 left-0 right-0 z-50 flex justify-center pointer-events-none">
        <nav 
          className="pointer-events-auto relative bg-black text-white rounded-b-[16px] sm:rounded-b-[18px] rounded-t-none px-3.5 py-1.5 sm:px-4 sm:py-1.5 flex items-center justify-between gap-4 sm:gap-6 shadow-2xl transition-all duration-200"
          style={{ width: 'auto', maxWidth: '720px' }}
          aria-label="Main Navigation"
        >
          {/* Left Inverted Concave Corner Wing (Fillet) */}
          <div className="absolute top-0 -left-5 w-5 h-5 overflow-hidden pointer-events-none hidden sm:block">
            <svg viewBox="0 0 20 20" fill="none" className="w-5 h-5">
              <path d="M0 0 H20 V20 C20 8.954 11.046 0 0 0 Z" fill="#000000" />
            </svg>
          </div>

          {/* Right Inverted Concave Corner Wing (Fillet) */}
          <div className="absolute top-0 -right-5 w-5 h-5 overflow-hidden pointer-events-none hidden sm:block">
            <svg viewBox="0 0 20 20" fill="none" className="w-5 h-5">
              <path d="M0 20 V0 H20 C8.954 0 0 8.954 0 20 Z" fill="#000000" />
            </svg>
          </div>

          {/* Left: Brand Icon + Title */}
          <a href="#" className="flex items-center gap-2 group shrink-0 select-none">
            <BlobiAvatar size="sm" />
            <span className="font-semibold text-[13.5px] sm:text-[14px] tracking-[-0.02em] text-white group-hover:text-sky-300 transition-colors">
              Blobi
            </span>
          </a>

          {/* Center Links */}
          <div className="hidden md:flex items-center gap-4 sm:gap-5 text-[12.5px] sm:text-[13px] font-medium tracking-[-0.015em]">
            <a 
              href="#features" 
              className="text-white/70 hover:text-white transition-colors"
            >
              Features
            </a>
            <a 
              href="#widgets" 
              className="text-white/70 hover:text-white transition-colors"
            >
              Widgets
            </a>
            <a 
              href="#pricing" 
              className="text-white/70 hover:text-white transition-colors"
            >
              Free vs Pro
            </a>
            <a 
              href="#faq" 
              className="text-white/70 hover:text-white transition-colors"
            >
              FAQ
            </a>
            {onOpenInfoModal && (
              <button 
                onClick={() => onOpenInfoModal('roadmap')} 
                className="text-white/70 hover:text-white transition-colors cursor-pointer"
              >
                Roadmap
              </button>
            )}
          </div>

          {/* Right: Download Button & Mobile Toggle */}
          <div className="flex items-center gap-2">
            <motion.button
              whileHover={{ scale: 1.02 }}
              whileTap={{ scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 500, damping: 30 }}
              onClick={onDownloadClick}
              className="inline-flex items-center gap-1.5 px-3 py-1 sm:px-3.5 sm:py-1.5 rounded-[7px] sm:rounded-[8px] bg-white text-black font-semibold text-[12px] sm:text-[12.5px] tracking-tight hover:bg-zinc-100 transition shadow-xs cursor-pointer"
            >
              <WindowsLogo className="w-3 h-3 fill-current" />
              <span>Download Blobi</span>
            </motion.button>

            {/* Mobile menu trigger */}
            <motion.button
              whileTap={{ scale: 0.92 }}
              onClick={() => setMobileMenuOpen(!mobileMenuOpen)}
              className="md:hidden p-1.5 rounded-lg text-zinc-400 hover:text-white hover:bg-white/10 transition cursor-pointer"
              aria-label="Toggle navigation menu"
            >
              {mobileMenuOpen ? <X className="w-4 h-4" /> : <Menu className="w-4 h-4" />}
            </motion.button>
          </div>
        </nav>
      </header>

      {/* Mobile Menu Drawer with Apple Fluid Spring & Inset Safety */}
      <AnimatePresence>
        {mobileMenuOpen && (
          <motion.div 
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.2 }}
            className="fixed inset-0 z-40 bg-black/80 backdrop-blur-2xl md:hidden flex flex-col justify-between p-6 pt-20"
            style={{ paddingBottom: 'calc(1.5rem + env(safe-area-inset-bottom, 0px))' }}
          >
            {/* Header row in mobile drawer */}
            <div className="flex items-center justify-between pb-4 border-b border-white/10">
              <div className="flex items-center gap-2">
                <BlobiAvatar size="sm" />
                <span className="font-semibold text-base text-white tracking-tight">Blobi</span>
              </div>
              <motion.button
                whileTap={{ scale: 0.92 }}
                onClick={() => setMobileMenuOpen(false)}
                className="p-2 rounded-full bg-white/10 text-zinc-300 hover:text-white"
                aria-label="Close menu"
              >
                <X className="w-5 h-5" />
              </motion.button>
            </div>

            {/* Navigation links with touch target >= 44px */}
            <motion.div 
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 10 }}
              transition={{ delay: 0.05, type: 'spring', stiffness: 450, damping: 30 }}
              className="flex flex-col gap-2 my-auto"
            >
              <a 
                href="#features" 
                onClick={() => setMobileMenuOpen(false)}
                className="flex items-center min-h-[48px] px-4 rounded-xl text-lg font-medium text-zinc-200 hover:text-white hover:bg-white/5 active:bg-white/10 transition-colors"
              >
                Features
              </a>
              <a 
                href="#widgets" 
                onClick={() => setMobileMenuOpen(false)}
                className="flex items-center min-h-[48px] px-4 rounded-xl text-lg font-medium text-zinc-200 hover:text-white hover:bg-white/5 active:bg-white/10 transition-colors"
              >
                Widgets
              </a>
              <a 
                href="#pricing" 
                onClick={() => setMobileMenuOpen(false)}
                className="flex items-center min-h-[48px] px-4 rounded-xl text-lg font-medium text-zinc-200 hover:text-white hover:bg-white/5 active:bg-white/10 transition-colors"
              >
                Free vs Pro
              </a>
              <a 
                href="#faq" 
                onClick={() => setMobileMenuOpen(false)}
                className="flex items-center min-h-[48px] px-4 rounded-xl text-lg font-medium text-zinc-200 hover:text-white hover:bg-white/5 active:bg-white/10 transition-colors"
              >
                FAQ
              </a>
              {onOpenInfoModal && (
                <button
                  onClick={() => {
                    setMobileMenuOpen(false);
                    onOpenInfoModal('roadmap');
                  }}
                  className="flex items-center min-h-[48px] px-4 rounded-xl text-lg font-medium text-zinc-200 hover:text-white hover:bg-white/5 active:bg-white/10 transition-colors text-left cursor-pointer"
                >
                  Roadmap
                </button>
              )}
            </motion.div>

            {/* Bottom action button */}
            <motion.div 
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 10 }}
              transition={{ delay: 0.1, type: 'spring', stiffness: 450, damping: 30 }}
              className="pt-4 border-t border-white/10"
            >
              <motion.button
                whileTap={{ scale: 0.97 }}
                onClick={() => {
                  setMobileMenuOpen(false);
                  onDownloadClick();
                }}
                className="w-full min-h-[50px] inline-flex items-center justify-center gap-2.5 px-6 rounded-2xl bg-white text-black font-semibold text-base shadow-lg cursor-pointer"
              >
                <WindowsLogo className="w-4 h-4 fill-current" />
                <span>Download Blobi for Windows</span>
              </motion.button>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
};
