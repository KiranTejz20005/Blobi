import React from 'react';
import { WindowsLogo } from './WindowsLogo';
import { BlobiAvatar } from './BlobiAvatar';
import { InfoModalTab } from './InfoModal';

interface FooterProps {
  onDownloadClick: () => void;
  onOpenInfoModal: (tab: InfoModalTab) => void;
}

export const Footer: React.FC<FooterProps> = ({ onDownloadClick, onOpenInfoModal }) => {
  return (
    <footer 
      className="w-full bg-[#050507] text-white relative overflow-hidden select-none"
      style={{ paddingBottom: 'calc(1rem + env(safe-area-inset-bottom, 0px))' }}
    >
      {/* 
        Top White Notch Shelf Tab dipping down from the white section above:
        In Framer (class framer-s3vu9c):
        width: 100%, max-width: 1120px, height: 40px, rounded-b-[18px], bg-white
        with left & right concave corner wings connecting to the black ceiling
      */}
      <div className="relative w-full flex justify-center pointer-events-none">
        <div className="relative w-full max-w-[1120px] h-[36px] sm:h-[40px] bg-white rounded-b-[18px]">
          {/* Left Concave Fillet Wing */}
          <div className="absolute top-0 -left-5 w-5 h-5 overflow-hidden pointer-events-none hidden sm:block">
            <svg viewBox="0 0 20 20" fill="none" className="w-5 h-5">
              <path d="M0 0 H20 V20 C20 8.954 11.046 0 0 0 Z" fill="#ffffff" />
            </svg>
          </div>

          {/* Right Concave Fillet Wing */}
          <div className="absolute top-0 -right-5 w-5 h-5 overflow-hidden pointer-events-none hidden sm:block">
            <svg viewBox="0 0 20 20" fill="none" className="w-5 h-5">
              <path d="M0 20 V0 H20 C8.954 0 0 8.954 0 20 Z" fill="#ffffff" />
            </svg>
          </div>
        </div>
      </div>

      {/* Main Footer Content Container */}
      <div className="max-w-6xl mx-auto px-6 sm:px-10 lg:px-12 pt-12 sm:pt-16 pb-6 sm:pb-8 relative z-10">
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-10 lg:gap-16">
          {/* Left Column: Brand, Tagline, Paragraph, CTA, Copyright, Built by */}
          <div className="lg:col-span-6 flex flex-col items-start">
            {/* App Icon + Title + Platform */}
            <div className="flex items-center gap-2.5 mb-5 sm:mb-6">
              <BlobiAvatar size="md" />
              <span className="font-bold text-[17px] sm:text-[18px] tracking-[-0.02em] text-white">
                Blobi
              </span>
              <span className="text-[12px] sm:text-[13px] text-white/40 font-normal ml-1">
                Windows app
              </span>
            </div>

            {/* Headline */}
            <h2 className="text-[30px] sm:text-[36px] md:text-[38px] font-extrabold tracking-[-0.03em] text-white leading-tight">
              Blobi.
              <span className="block font-instrument italic font-normal text-[32px] sm:text-[38px] md:text-[40px] text-white/95 tracking-normal mt-0.5">
                A little magic for your Windows desktop.
              </span>
            </h2>

            {/* Paragraph */}
            <p className="text-[13px] sm:text-[14px] text-white/60 leading-[1.65] max-w-[440px] mt-3.5 mb-6">
              Your music, focus, files, AI companions, and 31 desktop widgets. All one hover away inside one beautifully animated floating Dynamic Island.
            </p>

            {/* Download Button — Apple Native Tactile Pill */}
            <button
              onClick={onDownloadClick}
              className="w-full sm:w-auto inline-flex items-center justify-center gap-2.5 px-5 py-2.5 sm:px-5 sm:py-2.5 rounded-[10px] sm:rounded-[12px] bg-white text-black font-semibold text-[13px] sm:text-[14px] tracking-tight hover:bg-zinc-100 active:scale-[0.97] transition-all shadow-[0_2px_8px_rgba(0,0,0,0.12),0_1px_2px_rgba(255,255,255,0.08)] border border-white/20 mb-8 cursor-pointer"
            >
              <WindowsLogo className="w-3.5 h-3.5 fill-black" />
              <span>Download for Windows</span>
            </button>

            {/* Copyright & Kiran Teja Credit */}
            <div className="flex flex-col gap-1.5 text-[12px] sm:text-[13px] text-white/40">
              <p>© 2026 Blobi. All rights reserved.</p>
              <div className="flex items-center gap-1.5 text-white/70 pt-0.5">
                <span>Built with 💙 by</span>
                <span className="font-semibold text-white tracking-tight">Kiran Teja</span>
              </div>
            </div>
          </div>

          {/* Right Columns: Menu & Navigation/Legal Pages */}
          <div className="lg:col-span-6 grid grid-cols-2 gap-8 sm:gap-12 pt-2 lg:pt-0">
            {/* Column 1: Menu */}
            <div>
              <h6 className="font-semibold text-white/40 text-[12px] sm:text-[13px] mb-4 uppercase tracking-wider">
                Menu
              </h6>
              <ul className="space-y-3 text-[13px] sm:text-[14px] font-normal">
                <li><a href="#" className="text-[#8a92a0] hover:text-white transition-colors duration-150 inline-block py-0.5">Home</a></li>
                <li><a href="#features" className="text-[#8a92a0] hover:text-white transition-colors duration-150 inline-block py-0.5">Features</a></li>
                <li><a href="#widgets" className="text-[#8a92a0] hover:text-white transition-colors duration-150 inline-block py-0.5">Widgets</a></li>
                <li><a href="#pricing" className="text-[#8a92a0] hover:text-white transition-colors duration-150 inline-block py-0.5">Free vs Pro</a></li>
                <li><a href="#faq" className="text-[#8a92a0] hover:text-white transition-colors duration-150 inline-block py-0.5">FAQ</a></li>
                <li>
                  <button 
                    onClick={() => onOpenInfoModal('roadmap')} 
                    className="text-[#8a92a0] hover:text-white transition-colors duration-150 text-left cursor-pointer inline-block py-0.5"
                  >
                    Roadmap
                  </button>
                </li>
              </ul>
            </div>

            {/* Column 2: Navigation & In-Theme Pages */}
            <div>
              <h6 className="font-semibold text-white/40 text-[12px] sm:text-[13px] mb-4 uppercase tracking-wider">
                Navigation
              </h6>
              <ul className="space-y-3 text-[13px] sm:text-[14px] font-normal">
                <li>
                  <button 
                    onClick={() => onOpenInfoModal('contact')} 
                    className="text-[#8a92a0] hover:text-white transition-colors duration-150 text-left cursor-pointer inline-block py-0.5"
                  >
                    Contact
                  </button>
                </li>
                <li>
                  <button 
                    onClick={() => onOpenInfoModal('roadmap')} 
                    className="text-[#8a92a0] hover:text-white transition-colors duration-150 text-left cursor-pointer inline-block py-0.5"
                  >
                    Roadmap
                  </button>
                </li>
                <li>
                  <button 
                    onClick={() => onOpenInfoModal('privacy')} 
                    className="text-[#8a92a0] hover:text-white transition-colors duration-150 text-left cursor-pointer inline-block py-0.5"
                  >
                    Privacy policy
                  </button>
                </li>
                <li>
                  <button 
                    onClick={() => onOpenInfoModal('terms')} 
                    className="text-[#8a92a0] hover:text-white transition-colors duration-150 text-left cursor-pointer inline-block py-0.5"
                  >
                    Terms of service
                  </button>
                </li>
                <li>
                  <button 
                    onClick={() => onOpenInfoModal('portal')} 
                    className="text-[#8a92a0] hover:text-white transition-colors duration-150 text-left cursor-pointer inline-block py-0.5"
                  >
                    Customer portal
                  </button>
                </li>
              </ul>
            </div>
          </div>
        </div>
      </div>

      {/* 
        Apple Pro Keynote Horizon Stage Lighting & Luminous Floor Rim 
      */}
      <div 
        className="absolute bottom-0 left-1/2 -translate-x-1/2 w-full max-w-[1100px] h-[180px] pointer-events-none opacity-60 blur-[90px] select-none"
        style={{
          background: 'radial-gradient(ellipse at 50% 100%, rgba(255, 120, 40, 0.22) 0%, rgba(0, 128, 255, 0.16) 42%, rgba(0, 0, 0, 0) 75%)',
        }}
        aria-hidden="true"
      />

      {/* Razor-thin horizon specular light edge */}
      <div 
        className="absolute bottom-0 left-0 right-0 h-[1px] bg-gradient-to-r from-transparent via-white/15 to-transparent pointer-events-none select-none"
        aria-hidden="true"
      />

      {/* Gigantic Blobi Watermark Wordmark across bottom with Metallic Rim Light */}
      <div 
        className="w-full overflow-hidden text-center select-none pointer-events-none mt-6 sm:mt-10 -mb-5 sm:-mb-9 lg:-mb-13 relative z-0"
        aria-hidden="true"
      >
        <div 
          className="font-extrabold tracking-[-0.035em] leading-[0.85] whitespace-nowrap bg-gradient-to-b from-white/[0.16] via-zinc-800/40 to-zinc-950/80 bg-clip-text text-transparent drop-shadow-[0_1px_1px_rgba(255,255,255,0.04)]"
          style={{
            fontSize: 'clamp(80px, 18.5vw, 290px)',
            letterSpacing: 'clamp(-3px, -0.035em, -10px)',
          }}
        >
          Blobi
        </div>
      </div>
    </footer>
  );
};
