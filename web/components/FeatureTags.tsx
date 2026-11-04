import React from 'react';
import { motion } from 'motion/react';
import { 
  Sparkles, 
  Music, 
  Mic2, 
  Timer, 
  Bot, 
  FolderDown, 
  Layers, 
  Monitor, 
  CheckCircle2,
  Sliders,
  Cpu,
  Radio
} from 'lucide-react';

export const FeatureTags: React.FC = () => {
  const tagsRow1 = [
    { label: 'Dynamic Island', icon: Sparkles, color: 'text-[#0080ff]' },
    { label: 'Now Playing', icon: Music, color: 'text-pink-500' },
    { label: 'Live Lyrics', icon: Mic2, color: 'text-purple-500' },
    { label: 'Pomodoro Focus', icon: Timer, color: 'text-emerald-500' },
    { label: 'AI Coding Companion', icon: Bot, color: 'text-amber-500' },
    { label: 'Satellite Islands', icon: Radio, color: 'text-indigo-500' },
  ];

  const tagsRow2 = [
    { label: 'Desktop Shelf', icon: FolderDown, color: 'text-blue-600' },
    { label: '31 Widgets', icon: Layers, color: 'text-cyan-500' },
    { label: 'Hardware Telemetry', icon: Cpu, color: 'text-rose-500' },
    { label: 'Frosted Acrylic', icon: Sliders, color: 'text-violet-500' },
    { label: 'Multi-Monitor', icon: Monitor, color: 'text-sky-600' },
    { label: 'Windows 10 & 11', icon: CheckCircle2, color: 'text-emerald-600' },
  ];

  return (
    <section className="w-full max-w-5xl mx-auto px-4 text-center mt-8 sm:mt-12 mb-16 sm:mb-20">
      {/* Title */}
      <motion.h2
        initial={{ opacity: 0, y: 20 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, margin: '-50px' }}
        transition={{ type: 'spring', stiffness: 350, damping: 28 }}
        className="text-3xl sm:text-5xl md:text-6xl font-extrabold tracking-[-0.035em] text-[#0d0d0d] mb-4"
      >
        Everything you do.{' '}
        <span className="font-instrument italic font-normal text-3xl sm:text-5xl md:text-6xl">
          Inside one floating notch.
        </span>
      </motion.h2>

      {/* Subtitle */}
      <motion.p
        initial={{ opacity: 0, y: 15 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, margin: '-50px' }}
        transition={{ type: 'spring', stiffness: 350, damping: 28, delay: 0.08 }}
        className="max-w-2xl mx-auto text-[#666666] text-base sm:text-lg mb-8 leading-relaxed font-normal"
      >
        Inspired by Apple’s Dynamic Island and engineered natively for Windows 10 & 11. Control your music, run Pomodoro sessions, track AI agents, and keep files within arm’s reach.
      </motion.p>

      {/* Supaste-styled Subtle Gray Pill Cloud */}
      <motion.div
        initial={{ opacity: 0, y: 15 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, margin: '-50px' }}
        transition={{ type: 'spring', stiffness: 350, damping: 28, delay: 0.14 }}
        className="flex flex-col items-center gap-2 sm:gap-2.5 max-w-3xl mx-auto"
      >
        {/* Row 1 */}
        <div className="flex flex-wrap items-center justify-center gap-1.5 sm:gap-2">
          {tagsRow1.map((tag) => {
            const Icon = tag.icon;
            return (
              <motion.span
                key={tag.label}
                whileHover={{ scale: 1.03, y: -1 }}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-[#f4f4f6] hover:bg-[#ebecee] border border-[#e4e4e7]/70 text-[#27272a] text-xs sm:text-[13px] font-medium transition-colors cursor-default select-none shadow-[0_1px_2px_rgba(0,0,0,0.02)]"
              >
                <Icon className={`w-3.5 h-3.5 ${tag.color} shrink-0`} />
                <span>{tag.label}</span>
              </motion.span>
            );
          })}
        </div>

        {/* Row 2 */}
        <div className="flex flex-wrap items-center justify-center gap-1.5 sm:gap-2">
          {tagsRow2.map((tag) => {
            const Icon = tag.icon;
            return (
              <motion.span
                key={tag.label}
                whileHover={{ scale: 1.03, y: -1 }}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-[#f4f4f6] hover:bg-[#ebecee] border border-[#e4e4e7]/70 text-[#27272a] text-xs sm:text-[13px] font-medium transition-colors cursor-default select-none shadow-[0_1px_2px_rgba(0,0,0,0.02)]"
              >
                <Icon className={`w-3.5 h-3.5 ${tag.color} shrink-0`} />
                <span>{tag.label}</span>
              </motion.span>
            );
          })}
        </div>
      </motion.div>
    </section>
  );
};
