import React from 'react';
import { motion } from 'motion/react';
import { WindowsLogo } from './WindowsLogo';
import { InteractiveShelf } from './InteractiveShelf';
import { MEDIA_ASSETS } from '../data/content';

interface HeroProps {
  onDownloadClick: () => void;
}

export const Hero: React.FC<HeroProps> = ({ onDownloadClick }) => {
  const appleEase = [0.16, 1, 0.3, 1] as const;

  return (
    <section className="relative w-full overflow-hidden pt-20 sm:pt-24 md:pt-28 bg-white text-white">
      {/* 
        Signature Electric Blue Gradient Background:
        linear-gradient(180deg, #190096 0%, #0080ff 21%, #78d2ff 53%, rgba(255, 255, 255, 0) 100%)
      */}
      <div 
        className="absolute -top-[60px] -left-[60px] -right-[60px] h-[1200px] pointer-events-none select-none z-0"
        style={{
          background: 'linear-gradient(180deg, #190096 0%, #0080ff 21.0902%, #78d2ff 52.6658%, rgba(255, 255, 255, 0) 100%)',
          filter: 'blur(45px)',
          transform: 'translateZ(0)',
        }}
        aria-hidden="true"
      />

      {/* Center ambient glow */}
      <div 
        className="absolute top-0 left-1/2 -translate-x-1/2 w-[700px] h-[400px] bg-white/15 blur-[100px] rounded-full pointer-events-none z-0" 
        aria-hidden="true" 
      />

      <div className="relative max-w-4xl mx-auto px-4 text-center z-10">
        {/* Category Label: Windows Logo + Dynamic Island for Windows */}
        <motion.div 
          initial={{ opacity: 0, y: -8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.5, ease: appleEase }}
          className="inline-flex items-center justify-center gap-1.5 text-white/90 font-medium text-xs sm:text-[13px] mb-3 sm:mb-4 tracking-[-0.01em] drop-shadow-sm select-none cursor-default"
        >
          <WindowsLogo className="w-3.5 h-3.5 fill-white" />
          <span>Dynamic Island for Windows</span>
        </motion.div>

        {/* Hero Title */}
        <motion.div 
          initial={{ opacity: 0, y: 16 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.65, ease: appleEase, delay: 0.08 }}
          className="mb-4 sm:mb-5"
        >
          <h1 className="leading-none text-center">
            <span 
              className="block font-bold text-white"
              style={{
                fontFamily: 'Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
                fontSize: 'clamp(32px, 4.4vw, 60px)',
                lineHeight: 1.08,
                letterSpacing: '-0.035em',
                fontWeight: 700,
              }}
            >
              Your Windows desktop.
            </span>
            <span 
              className="block font-instrument italic font-normal text-white mt-1"
              style={{
                fontFamily: '"Instrument Serif", Georgia, serif',
                fontSize: 'clamp(36px, 4.9vw, 64px)',
                lineHeight: 1.08,
                letterSpacing: '-0.02em',
                fontStyle: 'italic',
                fontWeight: 400,
              }}
            >
              With a little more magic.
            </span>
          </h1>
        </motion.div>

        {/* Supporting description */}
        <motion.p 
          initial={{ opacity: 0, y: 14 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.65, ease: appleEase, delay: 0.16 }}
          className="mx-auto text-center font-normal px-2 mb-6 sm:mb-7"
          style={{
            fontFamily: 'Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
            maxWidth: '540px',
            fontSize: 'clamp(14px, 1.25vw, 17px)',
            lineHeight: '26px',
            color: 'rgba(255, 255, 255, 0.88)',
          }}
        >
          Music, focus sessions, AI coding companions, files, and 31 desktop widgets. All inside one beautifully animated Dynamic Island.
        </motion.p>

        {/* CTAs */}
        <motion.div 
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.65, ease: appleEase, delay: 0.24 }}
          className="flex flex-col items-center justify-center gap-3"
        >
          <div className="flex flex-wrap items-center justify-center gap-2.5 sm:gap-3">
            <motion.button
              whileHover={{ scale: 1.025 }}
              whileTap={{ scale: 0.97 }}
              transition={{ type: 'spring', stiffness: 450, damping: 25 }}
              onClick={onDownloadClick}
              className="inline-flex items-center justify-center gap-2 px-6 py-2.5 sm:px-7 sm:py-3 rounded-full bg-black text-white font-semibold text-xs sm:text-[14px] hover:bg-zinc-900 transition-colors shadow-xl hover:shadow-black/50 border border-white/10 group cursor-pointer"
            >
              <WindowsLogo className="w-3.5 h-3.5 fill-current transition-transform group-hover:scale-105" />
              <span>Download Blobi</span>
            </motion.button>
            <motion.a
              whileHover={{ scale: 1.025 }}
              whileTap={{ scale: 0.97 }}
              transition={{ type: 'spring', stiffness: 450, damping: 25 }}
              href="#features"
              className="inline-flex items-center justify-center px-5 py-2.5 sm:px-6 sm:py-3 rounded-full bg-white/10 hover:bg-white/20 text-white font-medium text-xs sm:text-[14px] backdrop-blur-md border border-white/20 transition-colors cursor-pointer"
            >
              Explore Features
            </motion.a>
          </div>

          {/* Microcopy / Badges */}
          <div className="flex flex-wrap items-center justify-center gap-x-6 sm:gap-x-7 gap-y-1 text-[11px] sm:text-xs text-white/75 font-medium pt-1.5 select-none">
            <span>Windows 10 & 11</span>
            <span>Free Forever</span>
            <span>Lifetime Pro Available</span>
          </div>
        </motion.div>
      </div>

      {/* Hero Mockup Scene with Live Interactive Blobi Dynamic Island Shelf */}
      <motion.div 
        initial={{ opacity: 0, y: 24, scale: 0.985 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.8, ease: appleEase, delay: 0.32 }}
        className="relative mt-9 sm:mt-12 w-full max-w-6xl mx-auto px-2 sm:px-4 z-10"
      >
        <div className="relative rounded-t-3xl overflow-hidden shadow-2xl border border-white/20 bg-zinc-950">
          {/* Windows Desktop Wallpaper Background with live floating island */}
          <div 
            className="w-full bg-cover bg-center min-h-[460px] sm:min-h-[520px] p-2.5 sm:p-5 md:p-6 flex items-start justify-center relative"
            style={{ 
              backgroundImage: `url(${MEDIA_ASSETS.windowsBloomBg})`,
              backgroundPosition: 'center 30%'
            }}
          >
            {/* Desktop dark vignette overlay */}
            <div className="absolute inset-0 bg-black/40 backdrop-blur-[2px] pointer-events-none" />

            {/* Live Interactive Blobi Dynamic Island Showcase */}
            <div className="relative z-10 w-full max-w-5xl">
              <InteractiveShelf onDownloadClick={onDownloadClick} />
            </div>
          </div>
        </div>

        {/* Seamless bottom fade into pure white */}
        <div 
          className="absolute bottom-0 left-0 right-0 h-24 sm:h-36 md:h-48 bg-gradient-to-t from-white via-white/80 to-transparent pointer-events-none z-10" 
          aria-hidden="true"
        />
      </motion.div>
    </section>
  );
};
