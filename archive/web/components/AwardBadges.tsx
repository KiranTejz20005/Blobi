import React from 'react';
import { motion } from 'motion/react';
import { Gift, ShieldCheck, Lock, Award, Star } from 'lucide-react';
import { WindowsLogo } from './WindowsLogo';

interface CircularStampProps {
  id: string;
  circleText: string;
  centerIcon: React.ReactNode;
  title: string;
  subtitle: string;
}

const CircularStamp: React.FC<CircularStampProps> = ({
  id,
  circleText,
  centerIcon,
  title,
  subtitle,
}) => {
  const pathId = `circle-path-${id}`;

  return (
    <motion.div
      whileHover={{ y: -3, scale: 1.04 }}
      transition={{ type: 'spring', stiffness: 400, damping: 25 }}
      className="flex flex-col items-center text-center group cursor-default select-none px-2"
    >
      {/* Circular Rotating Stamp Badge */}
      <div className="relative w-20 h-20 sm:w-22 sm:h-22 flex items-center justify-center mb-3">
        {/* Subtle Outer Ring */}
        <div className="absolute inset-0 rounded-full border border-zinc-200 group-hover:border-zinc-400 group-hover:shadow-md transition-all duration-300 bg-white" />

        {/* Rotating Circular Text Ring */}
        <svg
          viewBox="0 0 100 100"
          className="absolute inset-0 w-full h-full pointer-events-none animate-[spin_24s_linear_infinite] group-hover:[animation-duration:12s]"
        >
          <defs>
            <path
              id={pathId}
              d="M 50, 50 m -36, 0 a 36,36 0 1,1 72,0 a 36,36 0 1,1 -72,0"
              fill="none"
            />
          </defs>
          <text className="text-[8.5px] font-bold tracking-[2px] uppercase fill-zinc-800">
            <textPath href={`#${pathId}`} startOffset="0%">
              {circleText}
            </textPath>
          </text>
        </svg>

        {/* Center Static Icon */}
        <div className="relative z-10 w-9 h-9 rounded-full bg-zinc-50 border border-zinc-200/80 flex items-center justify-center shadow-xs text-zinc-900 group-hover:bg-[#0080ff] group-hover:text-white group-hover:border-[#0080ff] transition-colors duration-300">
          {centerIcon}
        </div>
      </div>

      {/* Label and Subtitle */}
      <span className="text-xs sm:text-[13px] font-bold text-[#0d0d0d] tracking-tight leading-snug">
        {title}
      </span>
      <span className="text-[11px] text-[#71717a] font-medium leading-tight mt-0.5">
        {subtitle}
      </span>
    </motion.div>
  );
};

export const AwardBadges: React.FC = () => {
  return (
    <section className="w-full max-w-5xl mx-auto px-4 pt-10 sm:pt-14 pb-8 sm:pb-10">
      {/* Supaste-inspired Circular Stamp Badges Row */}
      <motion.div
        initial={{ opacity: 0, y: 20 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, margin: '-40px' }}
        transition={{ type: 'spring', stiffness: 350, damping: 28 }}
        className="grid grid-cols-2 sm:grid-cols-4 gap-6 sm:gap-4 justify-items-center mb-8"
      >
        {/* Badge 1: Windows 10 & 11 Native Engine */}
        <CircularStamp
          id="win"
          circleText="WINDOWS 10 & 11 • NATIVE 64-BIT • "
          centerIcon={<WindowsLogo className="w-4 h-4 fill-current" />}
          title="Windows 10 & 11"
          subtitle="Native 64-bit Engine"
        />

        {/* Badge 2: Product Hunt Nominee */}
        <CircularStamp
          id="ph"
          circleText="PRODUCT HUNT • #1 DAILY NOMINEE • "
          centerIcon={
            <span className="font-extrabold font-mono text-sm leading-none">P</span>
          }
          title="Product Hunt #1"
          subtitle="Top Product Nominee"
        />

        {/* Badge 3: CSS Design Awards / Lifetime License */}
        <CircularStamp
          id="cssda"
          circleText="CSS DESIGN AWARDS • SPECIAL KUDOS • "
          centerIcon={<Award className="w-4 h-4 text-current" />}
          title="Lifetime License"
          subtitle="One-Time ₹99 Early-Bird"
        />

        {/* Badge 4: Local-First Privacy */}
        <CircularStamp
          id="privacy"
          circleText="LOCAL FIRST • ZERO TELEMETRY • "
          centerIcon={<Lock className="w-4 h-4 text-current" />}
          title="Local-First Privacy"
          subtitle="Zero Telemetry Guarantee"
        />
      </motion.div>

      {/* Recognition Ribbons */}
      <motion.div
        initial={{ opacity: 0 }}
        whileInView={{ opacity: 1 }}
        viewport={{ once: true }}
        transition={{ delay: 0.15, duration: 0.5 }}
        className="flex flex-wrap items-center justify-center gap-x-6 gap-y-2 text-xs text-zinc-500 font-medium"
      >
        <span className="flex items-center gap-1.5">
          <Gift className="w-3.5 h-3.5 text-emerald-600" />
          <span>Free Forever — No Credit Card Needed</span>
        </span>
        <span className="text-zinc-300 hidden sm:inline">·</span>
        <span className="flex items-center gap-1.5">
          <Star className="w-3.5 h-3.5 text-amber-500 fill-amber-500" />
          <span>CSSDA Best UI · UX · Innovation</span>
        </span>
        <span className="text-zinc-300 hidden sm:inline">·</span>
        <span className="flex items-center gap-1.5">
          <ShieldCheck className="w-3.5 h-3.5 text-[#0080ff]" />
          <span>Windows Hardware Accelerated 60/120 FPS</span>
        </span>
      </motion.div>
    </section>
  );
};
