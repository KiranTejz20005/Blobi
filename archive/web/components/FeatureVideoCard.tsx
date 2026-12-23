import React, { useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { 
  Play, 
  Pause, 
  SkipForward, 
  SkipBack, 
  Volume2, 
  Sparkles, 
  Timer, 
  FolderDown, 
  Layers, 
  Cpu, 
  Monitor, 
  Sliders, 
  CheckCircle2,
  FileCode,
  Radio,
  Clock,
  Bot,
  Activity
} from 'lucide-react';
import { BlobiAvatar } from './BlobiAvatar';

interface FeatureVideoCardProps {
  title: string;
  subtitle?: string;
  description: string;
  tag?: string;
  visualType?: 'notch' | 'music' | 'lyrics' | 'focus' | 'ai' | 'satellite' | 'shelf' | 'companion' | 'widgets' | 'telemetry' | 'customization' | 'multimonitor';
  id?: string;
}

export const FeatureVideoCard: React.FC<FeatureVideoCardProps> = ({
  title,
  subtitle,
  description,
  tag,
  visualType = 'notch',
  id,
}) => {
  const [isPlaying, setIsPlaying] = useState(true);
  const [focusRunning, setFocusRunning] = useState(true);
  const [activeTheme, setActiveTheme] = useState<'charcoal' | 'acrylic'>('acrylic');

  const appleSpring = { type: 'spring' as const, stiffness: 350, damping: 28 };

  return (
    <motion.div
      id={id}
      initial={{ opacity: 0, y: 30 }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: '-60px' }}
      transition={appleSpring}
      className="w-full max-w-5xl mx-auto px-4 my-10 sm:my-14"
    >
      <div className="bg-[#f7f7f7] border border-[#e5e5e5] rounded-[36px] sm:rounded-[44px] p-6 sm:p-10 md:p-12 shadow-[0_1px_3px_rgba(0,0,0,0.02)] overflow-hidden flex flex-col items-center text-center">
        {/* Category Pill Tag */}
        {(tag || subtitle) && (
          <div className="inline-flex items-center gap-1.5 px-3.5 py-1 rounded-full bg-white border border-zinc-200/90 text-zinc-800 text-xs font-semibold mb-4 select-none shadow-xs">
            <span className="w-2 h-2 rounded-full bg-[#0080ff] animate-pulse" />
            <span>{subtitle || tag}</span>
          </div>
        )}

        {/* Feature Title */}
        <h3 className="text-2xl sm:text-4xl md:text-[42px] font-extrabold tracking-[-0.035em] text-[#0d0d0d] mb-4 max-w-3xl leading-[1.14]">
          {title}
        </h3>

        {/* Description */}
        <p className="max-w-2xl text-[#666666] text-base sm:text-lg mb-8 leading-relaxed font-normal">
          {description}
        </p>

        {/* High-Craft Mockup Surface Container */}
        <div className="w-full rounded-2xl sm:rounded-3xl overflow-hidden shadow-[0_16px_40px_rgba(0,0,0,0.1)] border border-black/10 bg-zinc-950 p-4 sm:p-7 relative select-none">
          {/* Subtle ambient lighting */}
          <div className="absolute inset-0 bg-gradient-to-br from-blue-900/15 via-zinc-950 to-indigo-950/20 pointer-events-none" />

          {/* VISUAL 1: Core Dynamic Island Notch (home.png & preview.png) */}
          {visualType === 'notch' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-md bg-[#0d0d0d]/95 backdrop-blur-xl text-white rounded-full px-5 py-3 border border-white/20 shadow-2xl flex items-center justify-between gap-4 mb-6">
                <div className="flex items-center gap-2.5">
                  <BlobiAvatar size="sm" />
                  <span className="text-xs font-semibold text-white">Blobi Dynamic Island</span>
                </div>
                <div className="flex items-center gap-2 text-xs text-zinc-400">
                  <span className="relative flex h-2 w-2">
                    <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-60"></span>
                    <span className="relative inline-flex rounded-full h-2 w-2 bg-emerald-500"></span>
                  </span>
                  <span className="text-[11px] font-mono text-zinc-300">60 FPS Native</span>
                </div>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/preview.png"
                  alt="Dynamic Island resting at top of Windows 11 desktop"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 2: Now Playing Media Controls */}
          {visualType === 'music' && (
            <div className="relative z-10 flex flex-col items-center">
              {/* Floating interactive now-playing island */}
              <div className="w-full max-w-lg bg-black/90 backdrop-blur-2xl text-white rounded-3xl p-5 border border-white/20 shadow-2xl mb-6 text-left">
                <div className="flex items-center gap-4 mb-3">
                  <div className="w-14 h-14 rounded-2xl bg-gradient-to-tr from-pink-500 to-indigo-600 flex items-center justify-center shrink-0 shadow-md">
                    <Volume2 className="w-7 h-7 text-white" />
                  </div>
                  <div className="flex-1 min-w-0">
                    <div className="text-[11px] font-bold uppercase tracking-wider text-blue-400">Spotify Live</div>
                    <div className="text-sm sm:text-base font-bold text-white truncate">Blinding Lights — The Weeknd</div>
                    <div className="text-xs text-zinc-400 truncate">After Hours · 320 kbps High Quality</div>
                  </div>
                  <motion.button
                    whileHover={{ scale: 1.06 }}
                    whileTap={{ scale: 0.94 }}
                    onClick={() => setIsPlaying(!isPlaying)}
                    className="w-10 h-10 rounded-full bg-white text-black flex items-center justify-center hover:bg-zinc-200 transition cursor-pointer shrink-0 shadow-sm"
                  >
                    {isPlaying ? <Pause size={16} /> : <Play size={16} className="ml-0.5" />}
                  </motion.button>
                </div>
                {/* Progress bar */}
                <div className="w-full bg-white/20 h-1.5 rounded-full overflow-hidden">
                  <div className="bg-[#0080ff] h-full w-[64%] rounded-full" />
                </div>
                <div className="flex justify-between text-[10px] text-zinc-400 font-mono mt-1">
                  <span>2:14</span>
                  <span>3:20</span>
                </div>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/home.png"
                  alt="Blobi Home Tab with rich Now Playing card"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 3: Line-Synchronized Lyrics (LRCLIB) */}
          {visualType === 'lyrics' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-lg bg-black/85 backdrop-blur-xl border border-white/15 rounded-3xl p-6 text-left mb-6 shadow-2xl">
                <div className="text-[11px] font-bold text-purple-400 uppercase tracking-wider mb-2 flex items-center gap-1.5">
                  <Sparkles size={12} />
                  <span>Real-Time Lyrics via LRCLIB</span>
                </div>
                <div className="space-y-2 text-sm">
                  <p className="text-zinc-500 font-medium">I said, ooh, I'm blinded by the lights</p>
                  <p className="text-white text-base sm:text-lg font-bold bg-white/10 px-3 py-1.5 rounded-xl border border-white/10">
                    No, I can't sleep until I feel your touch
                  </p>
                  <p className="text-zinc-500 font-medium">I said, ooh, I'm drowning in the night</p>
                </div>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/home.png"
                  alt="Blobi synchronized media lyrics"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 4: Focus & Pomodoro Timer (focus.png) */}
          {visualType === 'focus' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-md bg-black/90 backdrop-blur-xl rounded-full px-5 py-3 border border-emerald-500/30 shadow-2xl flex items-center justify-between gap-4 mb-6">
                <div className="flex items-center gap-3">
                  <div className="w-7 h-7 rounded-full bg-emerald-500/20 text-emerald-400 flex items-center justify-center">
                    <Timer size={14} />
                  </div>
                  <div className="text-left">
                    <div className="text-xs font-bold text-white">Deep Work Sprint</div>
                    <div className="text-[10px] text-zinc-400">Sprint 3 of 4 · Pomodoro</div>
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <span className="text-sm font-mono font-bold text-emerald-400">21:45</span>
                  <motion.button
                    whileHover={{ scale: 1.1 }}
                    whileTap={{ scale: 0.9 }}
                    onClick={() => setFocusRunning(!focusRunning)}
                    className="p-1 rounded-full bg-white/10 hover:bg-white/20 text-white transition cursor-pointer"
                  >
                    {focusRunning ? <Pause size={12} /> : <Play size={12} />}
                  </motion.button>
                </div>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/focus.png"
                  alt="Authentic Focus and Pomodoro Workspace"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 5: AI Coding Companion (companion.png) */}
          {visualType === 'ai' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-lg bg-black/90 backdrop-blur-xl rounded-3xl p-5 border border-purple-500/30 shadow-2xl text-left mb-6">
                <div className="flex items-center justify-between mb-3">
                  <div className="flex items-center gap-2">
                    <Bot className="w-5 h-5 text-purple-400" />
                    <span className="text-xs font-bold text-white">Claude Code & Cursor Hook</span>
                  </div>
                  <span className="px-2.5 py-0.5 rounded-full bg-purple-500/20 text-purple-300 text-[10px] font-semibold animate-pulse">
                    Thinking Orb Active
                  </span>
                </div>
                <div className="text-xs text-zinc-300 mb-2">
                  "Refactoring Tailwind v4 tokens across 14 components..."
                </div>
                <div className="flex items-center justify-between text-[11px] text-zinc-500 font-mono">
                  <span>Tokens: 4,820 / 200k</span>
                  <span>Model: Claude 3.7 Sonnet</span>
                </div>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/companion.png"
                  alt="Authentic AI Companion and Coding Agent Telemetry"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 6: Dynamic Satellite Islands */}
          {visualType === 'satellite' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="flex items-center justify-center gap-3 mb-6 select-none">
                {/* Left Satellite Capsule */}
                <div className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-black/90 border border-white/20 text-white text-xs shadow-xl backdrop-blur-xl">
                  <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                  <span className="font-mono text-[11px]">Focus 25:00</span>
                </div>
                {/* Main Notch */}
                <div className="px-5 py-2 rounded-full bg-[#0d0d0d] border border-[#0080ff]/50 text-white text-xs font-semibold shadow-2xl flex items-center gap-2">
                  <BlobiAvatar size="xs" />
                  <span>Main Dynamic Island</span>
                </div>
                {/* Right Satellite Capsule */}
                <div className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-black/90 border border-white/20 text-white text-xs shadow-xl backdrop-blur-xl">
                  <span className="w-2 h-2 rounded-full bg-pink-400" />
                  <span className="text-[11px] font-medium">Spotify Playing</span>
                </div>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/home.png"
                  alt="Dynamic Satellite Multitasking Capsules"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 7: Desktop Shelf (shelf.png) */}
          {visualType === 'shelf' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-md bg-black/90 backdrop-blur-xl rounded-full px-5 py-2.5 border border-white/20 shadow-2xl flex items-center justify-between text-xs text-white mb-6">
                <div className="flex items-center gap-2">
                  <FolderDown size={14} className="text-[#0080ff]" />
                  <span className="font-semibold">Desktop Shelf</span>
                </div>
                <span className="text-[11px] text-zinc-400 font-mono">Drag & Drop Park Ready</span>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/shelf.png"
                  alt="Authentic Desktop Shelf file parking"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 8: Companion Mascot (companion.png & look.png) */}
          {visualType === 'companion' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/companion.png"
                  alt="Blobi Companion Mascot customization"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 9: 31 Desktop Widgets (widgets.png) */}
          {visualType === 'widgets' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/widgets.png"
                  alt="31 Desktop Widgets catalog"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 10: Hardware Telemetry (screen-time.png) */}
          {visualType === 'telemetry' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-md bg-black/90 backdrop-blur-xl rounded-2xl p-4 border border-white/20 shadow-2xl text-left mb-6 text-white">
                <div className="flex items-center justify-between text-xs font-semibold mb-3">
                  <div className="flex items-center gap-1.5 text-rose-400">
                    <Activity size={14} />
                    <span>Hardware Telemetry</span>
                  </div>
                  <span className="font-mono text-[11px] text-zinc-400">WinUI Throttled 0% CPU</span>
                </div>
                <div className="grid grid-cols-4 gap-2 text-center font-mono">
                  <div className="p-2 rounded-xl bg-white/5 border border-white/10">
                    <div className="text-[10px] text-zinc-400">CPU</div>
                    <div className="text-xs font-bold text-white">12%</div>
                  </div>
                  <div className="p-2 rounded-xl bg-white/5 border border-white/10">
                    <div className="text-[10px] text-zinc-400">RAM</div>
                    <div className="text-xs font-bold text-white">4.2 GB</div>
                  </div>
                  <div className="p-2 rounded-xl bg-white/5 border border-white/10">
                    <div className="text-[10px] text-zinc-400">GPU</div>
                    <div className="text-xs font-bold text-white">8%</div>
                  </div>
                  <div className="p-2 rounded-xl bg-white/5 border border-white/10">
                    <div className="text-[10px] text-zinc-400">FPS</div>
                    <div className="text-xs font-bold text-emerald-400">120</div>
                  </div>
                </div>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/screen-time.png"
                  alt="Screen time and system telemetry statistics"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}

          {/* VISUAL 11: Themes & Customization (look.png & settings.png) */}
          {visualType === 'customization' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="flex items-center gap-1.5 p-1 rounded-full bg-white/10 backdrop-blur-xl border border-white/15 mb-6 select-none relative">
                <button
                  onClick={() => setActiveTheme('acrylic')}
                  className={`relative px-4 py-1.5 rounded-full text-xs font-semibold transition-colors duration-200 cursor-pointer ${
                    activeTheme === 'acrylic' ? 'text-black' : 'text-zinc-300 hover:text-white'
                  }`}
                >
                  {activeTheme === 'acrylic' && (
                    <motion.div
                      layoutId="theme-active-indicator"
                      className="absolute inset-0 bg-white rounded-full shadow-sm"
                      transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                    />
                  )}
                  <span className="relative z-10">Live Frosted Acrylic</span>
                </button>
                <button
                  onClick={() => setActiveTheme('charcoal')}
                  className={`relative px-4 py-1.5 rounded-full text-xs font-semibold transition-colors duration-200 cursor-pointer ${
                    activeTheme === 'charcoal' ? 'text-black' : 'text-zinc-300 hover:text-white'
                  }`}
                >
                  {activeTheme === 'charcoal' && (
                    <motion.div
                      layoutId="theme-active-indicator"
                      className="absolute inset-0 bg-white rounded-full shadow-sm"
                      transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                    />
                  )}
                  <span className="relative z-10">Matte Charcoal</span>
                </button>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl relative min-h-[300px]">
                <AnimatePresence mode="wait">
                  <motion.img
                    key={activeTheme}
                    initial={{ opacity: 0.7 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0.7 }}
                    transition={{ duration: 0.2 }}
                    src={activeTheme === 'acrylic' ? '/assets/screenshots/look.png' : '/assets/screenshots/settings.png'}
                    alt="Matte Charcoal vs Live Frosted Acrylic Theme"
                    className="w-full h-auto object-cover"
                  />
                </AnimatePresence>
              </div>
            </div>
          )}

          {/* VISUAL 12: Multi-Monitor Support */}
          {visualType === 'multimonitor' && (
            <div className="relative z-10 flex flex-col items-center">
              <div className="w-full max-w-md bg-black/90 backdrop-blur-xl rounded-full px-5 py-2.5 border border-white/20 shadow-2xl flex items-center justify-between text-xs text-white mb-6">
                <div className="flex items-center gap-2">
                  <Monitor size={14} className="text-sky-400" />
                  <span className="font-semibold">Display Selection & Screen Edge Snapping</span>
                </div>
                <span className="text-[11px] text-zinc-400 font-mono">Display 1 (Primary)</span>
              </div>
              <div className="w-full max-w-3xl rounded-xl overflow-hidden border border-white/15 shadow-2xl">
                <img
                  src="/assets/screenshots/settings.png"
                  alt="Multi-Monitor Display Settings"
                  className="w-full h-auto object-cover"
                />
              </div>
            </div>
          )}
        </div>
      </div>
    </motion.div>
  );
};
