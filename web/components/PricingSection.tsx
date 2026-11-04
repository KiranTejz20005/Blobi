import React, { useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { Check, Flame, ShieldCheck, Zap } from 'lucide-react';
import { WindowsLogo } from './WindowsLogo';
import { PRICING_TIERS, PRICING_CONFIG } from '../data/content';

interface PricingSectionProps {
  onDownloadClick: () => void;
}

export const PricingSection: React.FC<PricingSectionProps> = ({ onDownloadClick }) => {
  const [selectedTierId, setSelectedTierId] = useState<'pro' | 'free' | 'multi'>('pro');

  const [claimedSpots] = useState(PRICING_CONFIG.currentQueueClaimed);
  const totalSpots = PRICING_CONFIG.totalOfferSpots;
  const spotsLeft = totalSpots - claimedSpots;
  const progressPercent = Math.round((claimedSpots / totalSpots) * 100);

  const freeTier = PRICING_TIERS.find((t) => t.id === 'free') || PRICING_TIERS[0];
  const proTier = PRICING_TIERS.find((t) => t.id === 'pro') || PRICING_TIERS[1];

  const appleSpring = { type: 'spring' as const, stiffness: 350, damping: 28 };

  const activeData = {
    free: {
      name: freeTier.name,
      badge: 'Free Forever',
      price: 'Free',
      originalPrice: null,
      saveText: 'Zero Cost',
      devices: '1 PC License',
      description: freeTier.description,
      features: freeTier.features,
      ctaText: freeTier.ctaText,
    },
    pro: {
      name: proTier.name,
      badge: proTier.badge,
      price: proTier.priceFormatted,
      originalPrice: proTier.originalPriceFormatted,
      saveText: 'Save 75%',
      devices: '1 PC Lifetime License',
      description: proTier.description,
      features: proTier.features,
      ctaText: proTier.ctaText,
    },
    multi: {
      name: 'Family & Multi-PC',
      badge: 'Best Value',
      price: '₹249',
      originalPrice: '₹799',
      saveText: 'Save 68%',
      devices: 'Up to 3 Windows PCs',
      description: 'Run Blobi across your desktop workstation, coding laptop, and home PC with unified sync.',
      features: [
        ...proTier.features.filter((f) => !f.includes('3 concurrent')),
        '3 Windows PCs license with remote device management',
        'Priority feature roadmap voting & community support',
      ],
      ctaText: 'Get 3-PC Lifetime',
    },
  }[selectedTierId];

  return (
    <section id="pricing" className="relative w-full py-20 sm:py-28 overflow-hidden bg-white text-[#0d0d0d]">
      {/* Electric Blue Gradient Glow Backdrop — Exact Supaste Atmosphere */}
      <div
        className="absolute top-0 left-1/2 -translate-x-1/2 w-full max-w-5xl h-[420px] pointer-events-none opacity-40 blur-[80px]"
        style={{
          background: 'linear-gradient(180deg, #190096 0%, #0080ff 30%, #78d2ff 65%, rgba(255, 255, 255, 0) 100%)',
        }}
      />

      <div className="relative z-10 max-w-4xl mx-auto px-4 text-center">
        {/* Eyebrow Pill */}
        <motion.div
          initial={{ opacity: 0, y: -10 }}
          whileInView={{ opacity: 1, y: 0 }}
          viewport={{ once: true }}
          transition={appleSpring}
          className="inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-white/90 border border-zinc-200 text-zinc-800 text-xs font-semibold mb-4 select-none shadow-xs"
        >
          <Flame className="w-3.5 h-3.5 text-amber-500 fill-amber-500" />
          <span>Limited offer for early users 🥳</span>
        </motion.div>

        {/* Section Headline */}
        <motion.h2
          initial={{ opacity: 0, y: 15 }}
          whileInView={{ opacity: 1, y: 0 }}
          viewport={{ once: true }}
          transition={{ ...appleSpring, delay: 0.05 }}
          className="text-4xl sm:text-6xl font-extrabold tracking-[-0.035em] text-[#0d0d0d] mb-3 leading-[1.08]"
        >
          One price.{' '}
          <span className="font-instrument italic font-normal text-4xl sm:text-6xl">
            Lifetime access.
          </span>
        </motion.h2>

        {/* Subtitle */}
        <motion.p
          initial={{ opacity: 0, y: 15 }}
          whileInView={{ opacity: 1, y: 0 }}
          viewport={{ once: true }}
          transition={{ ...appleSpring, delay: 0.1 }}
          className="text-[#666666] text-base sm:text-lg max-w-xl mx-auto mb-3 font-normal"
        >
          One-time payment. No subscription. Get lifetime access to Blobi on your Windows PC.
        </motion.p>

        {/* Risk-free Guarantee Line */}
        <motion.p
          initial={{ opacity: 0 }}
          whileInView={{ opacity: 1 }}
          viewport={{ once: true }}
          transition={{ ...appleSpring, delay: 0.15 }}
          className="text-[#71717a] text-xs sm:text-sm max-w-lg mx-auto mb-10 flex items-center justify-center gap-1.5"
        >
          <ShieldCheck className="w-4 h-4 text-emerald-600 shrink-0" />
          <span>Try it risk-free. 14-day refund guarantee · Zero recurring fees</span>
        </motion.p>

        {/* Centered Supaste-Style White Card with Top Black Notch Tab */}
        <motion.div
          initial={{ opacity: 0, y: 30 }}
          whileInView={{ opacity: 1, y: 0 }}
          viewport={{ once: true }}
          transition={appleSpring}
          className="relative max-w-md sm:max-w-lg mx-auto bg-white border border-[#e5e5e5] rounded-[36px] sm:rounded-[40px] pt-14 pb-8 sm:pb-10 px-6 sm:px-10 shadow-[0_20px_60px_-15px_rgba(0,0,0,0.07),0_0_0_1px_rgba(0,0,0,0.04)] text-left select-none overflow-hidden"
        >
          {/* Top Docked Black Notch Tab with Concave Fillet Wings */}
          <div className="absolute -top-[1px] left-1/2 -translate-x-1/2">
            <div className="relative h-9 sm:h-10 px-5 sm:px-6 bg-[#0d0d0d] rounded-b-[16px] sm:rounded-b-[18px] flex items-center justify-center gap-2">
              {/* Left Inverted Concave Fillet Wing with 2px seamless overlap */}
              <div 
                className="absolute top-0 pointer-events-none"
                style={{ left: '-20px', width: '22px', height: '20px' }}
              >
                <svg viewBox="0 0 22 20" fill="none" className="w-[22px] h-[20px]" style={{ display: 'block' }}>
                  <path d="M 0 0 L 22 0 L 22 20 L 20 20 C 20 8.954 11.046 0 0 0 Z" fill="#0d0d0d" />
                </svg>
              </div>

              {/* Center Content */}
              <WindowsLogo className="w-3.5 h-3.5 fill-white" />
              <span className="text-white text-xs sm:text-[13px] font-bold tracking-tight whitespace-nowrap">
                Blobi app for Windows
              </span>

              {/* Right Inverted Concave Fillet Wing with 2px seamless overlap */}
              <div 
                className="absolute top-0 pointer-events-none"
                style={{ right: '-20px', width: '22px', height: '20px' }}
              >
                <svg viewBox="0 0 22 20" fill="none" className="w-[22px] h-[20px]" style={{ display: 'block' }}>
                  <path d="M 0 0 L 22 0 C 10.954 0 2 8.954 2 20 L 0 20 Z" fill="#0d0d0d" />
                </svg>
              </div>
            </div>
          </div>

          {/* Segmented Device Switcher Pills with Apple Fluid Spring */}
          <div className="w-full bg-[#f4f4f6] p-1 rounded-full flex items-center justify-between mb-8 border border-[#e4e4e7]/60 relative">
            {(['pro', 'free', 'multi'] as const).map((tierId) => {
              const label = tierId === 'pro' ? '1 PC (Pro)' : tierId === 'free' ? 'Free Edition' : '3 PCs Family';
              const isActive = selectedTierId === tierId;
              return (
                <button
                  key={tierId}
                  onClick={() => setSelectedTierId(tierId)}
                  className={`relative flex-1 py-1.5 text-xs sm:text-[13px] font-semibold rounded-full transition-colors duration-200 cursor-pointer select-none ${
                    isActive ? 'text-[#0d0d0d]' : 'text-zinc-500 hover:text-zinc-900'
                  }`}
                >
                  {isActive && (
                    <motion.div
                      layoutId="pricing-active-pill"
                      className="absolute inset-0 bg-white rounded-full shadow-[0_1px_3px_rgba(0,0,0,0.08)]"
                      transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                    />
                  )}
                  <span className="relative z-10">{label}</span>
                </button>
              );
            })}
          </div>

          {/* Price Header */}
          <AnimatePresence mode="wait">
            <motion.div
              key={selectedTierId}
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.15 }}
            >
              <div className="flex items-baseline gap-3 mb-1">
                <span className="text-5xl sm:text-6xl font-extrabold text-[#0d0d0d] tracking-tight">
                  {activeData.price}
                </span>
                {activeData.originalPrice && (
                  <span className="text-xl sm:text-2xl text-zinc-400 line-through font-normal">
                    {activeData.originalPrice}
                  </span>
                )}
                {activeData.saveText && (
                  <span className="text-[11px] font-bold text-emerald-700 bg-emerald-50 px-2.5 py-0.5 rounded-full border border-emerald-200 uppercase tracking-wider">
                    {activeData.saveText}
                  </span>
                )}
              </div>

              <div className="text-xs font-semibold text-zinc-500 mb-6">
                {activeData.devices} · {activeData.badge}
              </div>

              {/* Early-Bird Progress Bar (shown for Pro tier) */}
              {selectedTierId === 'pro' && (
                <div className="p-3.5 rounded-2xl bg-[#f7f7f7] border border-[#e5e5e5] mb-6">
                  <div className="flex items-center justify-between text-xs font-semibold mb-2">
                    <span className="text-[#0d0d0d]">Limited offer for early users 🥳</span>
                    <span className="text-emerald-700 font-bold">{spotsLeft} spots left</span>
                  </div>
                  <div className="w-full bg-zinc-200 h-2 rounded-full overflow-hidden">
                    <motion.div
                      initial={{ width: 0 }}
                      animate={{ width: `${progressPercent}%` }}
                      transition={{ duration: 0.8, ease: 'easeOut' }}
                      className="bg-gradient-to-r from-[#0080ff] to-[#78d2ff] h-full rounded-full"
                    />
                  </div>
                  <div className="flex justify-between text-[11px] text-[#71717a] mt-1 font-medium">
                    <span>Current Queue: #{claimedSpots + 1} of {totalSpots}</span>
                    <span>Standard ₹399 after spot #25</span>
                  </div>
                </div>
              )}

              {/* Description */}
              <p className="text-[#555555] text-xs sm:text-sm mb-6 leading-relaxed">
                {activeData.description}
              </p>

              {/* Features Checklist with Circular Checkmarks */}
              <ul className="space-y-3 mb-8 pt-4 border-t border-zinc-100 text-xs sm:text-sm text-[#0d0d0d]">
                {activeData.features.map((feat) => (
                  <li key={feat} className="flex items-start gap-3">
                    <div className="w-5 h-5 rounded-full bg-zinc-100 border border-zinc-200/80 flex items-center justify-center shrink-0 mt-0.5 text-zinc-800">
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <span className="font-medium text-zinc-800">{feat}</span>
                  </li>
                ))}
              </ul>
            </motion.div>
          </AnimatePresence>

          {/* Primary CTA Button */}
          <motion.button
            whileHover={{ scale: 1.02, y: -1 }}
            whileTap={{ scale: 0.98 }}
            onClick={onDownloadClick}
            className="w-full py-4 rounded-full bg-[#0d0d0d] hover:bg-zinc-800 text-white font-bold text-sm sm:text-base tracking-tight transition-all flex items-center justify-center gap-2 shadow-xl cursor-pointer"
          >
            {selectedTierId === 'pro' ? (
              <Zap className="w-4 h-4 text-amber-400 fill-amber-400" />
            ) : (
              <WindowsLogo className="w-4 h-4 fill-white" />
            )}
            <span>
              {selectedTierId === 'pro'
                ? 'Get Lifetime Pro — Instant Activation'
                : selectedTierId === 'multi'
                ? 'Get 3-PC Lifetime License'
                : 'Download for Windows for Free'}
            </span>
          </motion.button>

          {/* Micro Guarantee Note */}
          <div className="text-center text-[11px] text-zinc-400 mt-4 leading-normal">
            Instant activation key delivered via email · 14-day money-back guarantee
          </div>
        </motion.div>

        {/* Footer Guarantee Caption */}
        <p className="text-center text-xs text-zinc-400 max-w-md mx-auto mt-6">
          Secure checkout by Dodo Payments & Microsoft Store. Prices in INR / USD. Includes all future updates.
        </p>
      </div>
    </section>
  );
};
