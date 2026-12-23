import React, { useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { 
  Calendar, 
  Clock, 
  FileText, 
  Calculator, 
  ArrowRightLeft, 
  Cpu, 
  Activity, 
  Battery, 
  Volume2, 
  Wifi, 
  CloudSun, 
  Hourglass,
  Check,
  Sparkles,
  Layers
} from 'lucide-react';
import { WindowsLogo } from './WindowsLogo';

export const CustomCategoriesCard: React.FC = () => {
  const [selectedCategory, setSelectedCategory] = useState<'productivity' | 'hardware' | 'system'>('productivity');
  const [copiedItem, setCopiedItem] = useState<string | null>(null);

  const categories = [
    { id: 'productivity', name: 'Productivity', count: 12 },
    { id: 'hardware', name: 'Hardware Telemetry', count: 8 },
    { id: 'system', name: 'System & Everyday', count: 11 },
  ] as const;

  const widgetLists = {
    productivity: [
      { name: 'Calendar', icon: Calendar, desc: 'Events & agendas' },
      { name: 'World Clock', icon: Clock, desc: 'Timezones & offsets' },
      { name: 'Quick Notes', icon: FileText, desc: 'Scratchpad & snippets' },
      { name: 'Calculator', icon: Calculator, desc: 'Instant math solver' },
      { name: 'Unit Converter', icon: ArrowRightLeft, desc: 'Units & currencies' },
    ],
    hardware: [
      { name: 'CPU Monitor', icon: Cpu, desc: 'Load & frequency' },
      { name: 'GPU Load', icon: Activity, desc: 'VRAM & thermals' },
      { name: 'RAM Usage', icon: Activity, desc: 'Memory pressure' },
      { name: 'Disk I/O', icon: Activity, desc: 'Read/write rates' },
      { name: 'Battery Health', icon: Battery, desc: 'Charge & runtime' },
    ],
    system: [
      { name: 'Audio Output', icon: Volume2, desc: 'Switch devices' },
      { name: 'Network Speed', icon: Wifi, desc: 'Bandwidth & ping' },
      { name: 'Weather Forecast', icon: CloudSun, desc: 'Rain & AQI alerts' },
      { name: 'Screen Time', icon: Hourglass, desc: 'Daily productivity' },
    ]
  };

  const handleSelectWidget = (name: string) => {
    setCopiedItem(name);
    setTimeout(() => setCopiedItem(null), 2200);
  };

  const appleSpring = { type: 'spring' as const, stiffness: 350, damping: 28 };

  return (
    <div id="widgets" className="w-full max-w-5xl mx-auto px-4 my-12 sm:my-16">
      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        {/* Card 1: 31 Curated Desktop Widgets */}
        <motion.div
          initial={{ opacity: 0, y: 25 }}
          whileInView={{ opacity: 1, y: 0 }}
          viewport={{ once: true, margin: '-50px' }}
          transition={appleSpring}
          className="bg-[#f7f7f7] border border-[#e5e5e5] rounded-[36px] sm:rounded-[40px] p-7 sm:p-10 shadow-[0_1px_3px_rgba(0,0,0,0.02)] flex flex-col justify-between"
        >
          <div>
            {/* Pill tag */}
            <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-white border border-zinc-200/90 text-zinc-800 text-xs font-semibold mb-4 select-none shadow-xs">
              <Layers className="w-3.5 h-3.5 text-[#0080ff]" />
              <span>Modular Desktop Tools</span>
            </div>

            <h3 className="text-2xl sm:text-3xl font-extrabold tracking-[-0.03em] text-[#0d0d0d] mb-3">
              31 Desktop Widgets
            </h3>

            <p className="text-[#4b5563] text-sm sm:text-base leading-relaxed mb-6 font-normal">
              Build your personal desktop command center. Switch between hardware telemetry, productivity calendars, audio switches, and system shortcuts with a single click.
            </p>

            {/* Category Segmented Controls with Apple Fluid Spring */}
            <div className="flex flex-wrap items-center gap-1.5 p-1 bg-[#eeeeee]/80 rounded-full border border-[#e3e3e3] mb-6 relative">
              {categories.map((cat) => {
                const isActive = selectedCategory === cat.id;
                return (
                  <button
                    key={cat.id}
                    onClick={() => setSelectedCategory(cat.id)}
                    className={`relative flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-xs font-semibold transition-colors duration-200 cursor-pointer select-none ${
                      isActive ? 'text-[#0d0d0d]' : 'text-[#666666] hover:text-[#0d0d0d]'
                    }`}
                  >
                    {isActive && (
                      <motion.div
                        layoutId="widget-active-tab"
                        className="absolute inset-0 bg-white rounded-full shadow-[0_1px_3px_rgba(0,0,0,0.08)]"
                        transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                      />
                    )}
                    <span className="relative z-10">{cat.name}</span>
                    <span className="relative z-10 text-[10px] text-zinc-400 font-mono">({cat.count})</span>
                  </button>
                );
              })}
            </div>

            {/* Widget Pills Grid with Fluid Crossfade */}
            <AnimatePresence mode="wait">
              <motion.div
                key={selectedCategory}
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.16 }}
                className="grid grid-cols-1 sm:grid-cols-2 gap-2.5"
              >
                {widgetLists[selectedCategory].map((w) => {
                  const Icon = w.icon;
                  const isSelected = copiedItem === w.name;
                  return (
                    <motion.button
                      key={w.name}
                      whileHover={{ scale: 1.015, y: -1 }}
                      whileTap={{ scale: 0.98 }}
                      onClick={() => handleSelectWidget(w.name)}
                      className="p-3 rounded-2xl bg-[#f7f7f7] hover:bg-zinc-100/90 border border-[#e3e3e3] flex items-center justify-between text-left transition active:scale-95 cursor-pointer group"
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <div className="w-8 h-8 rounded-xl bg-white border border-zinc-200 flex items-center justify-center shrink-0 shadow-xs">
                          <Icon className="w-4 h-4 text-[#0080ff]" />
                        </div>
                        <div className="min-w-0">
                          <div className="text-xs font-bold text-[#0d0d0d] truncate">{w.name}</div>
                          <div className="text-[10px] text-[#71717a] truncate">{w.desc}</div>
                        </div>
                      </div>
                      {isSelected ? (
                        <Check className="w-3.5 h-3.5 text-emerald-600 shrink-0" />
                      ) : (
                        <span className="text-[10px] text-zinc-400 group-hover:text-zinc-700 transition">Pin</span>
                      )}
                    </motion.button>
                  );
                })}
              </motion.div>
            </AnimatePresence>
          </div>

          <div className="pt-6 mt-6 border-t border-zinc-100 flex items-center justify-between text-xs text-[#71717a]">
            <span>Included in Lifetime Pro</span>
            <span className="text-emerald-600 font-semibold">Zero CPU impact when idle</span>
          </div>
        </motion.div>

        {/* Card 2: Authentic Widgets Visual Showcase */}
        <motion.div
          initial={{ opacity: 0, y: 25 }}
          whileInView={{ opacity: 1, y: 0 }}
          viewport={{ once: true, margin: '-50px' }}
          transition={{ ...appleSpring, delay: 0.1 }}
          className="bg-[#f7f7f7] border border-[#e5e5e5] rounded-[36px] sm:rounded-[40px] p-7 sm:p-10 shadow-[0_1px_3px_rgba(0,0,0,0.02)] flex flex-col justify-between"
        >
          <div>
            <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-white border border-zinc-200/90 text-zinc-800 text-xs font-semibold mb-4 select-none shadow-xs">
              <Sparkles className="w-3.5 h-3.5 text-amber-500" />
              <span>Full Interface Preview</span>
            </div>

            <h3 className="text-2xl sm:text-3xl font-extrabold tracking-[-0.03em] text-[#0d0d0d] mb-3">
              One Keystroke Away
            </h3>

            <p className="text-[#4b5563] text-sm sm:text-base leading-relaxed mb-6 font-normal">
              Hover over the top screen bezel or tap your custom hotkey to reveal the entire widget drawer without minimizing your active code or games.
            </p>

            <div className="rounded-2xl overflow-hidden border border-zinc-200 shadow-md bg-zinc-950">
              <img
                src="/assets/screenshots/widgets.png"
                alt="Blobi 31 desktop widgets screenshot"
                className="w-full h-auto object-cover hover:scale-102 transition-transform duration-300"
              />
            </div>
          </div>

          <div className="pt-6 mt-6 border-t border-zinc-100 flex items-center justify-between text-xs text-[#71717a]">
            <span className="flex items-center gap-1">
              <WindowsLogo className="w-3 h-3 fill-current" />
              WinUI 3 Hardware Acceleration
            </span>
            <span className="font-mono text-zinc-500">60/120 FPS</span>
          </div>
        </motion.div>
      </div>
    </div>
  );
};
