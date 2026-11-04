import React, { useState, useRef, useEffect } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { 
  Search, 
  X, 
  Star, 
  LayoutGrid, 
  List, 
  Check, 
  Wifi, 
  Volume2, 
  ExternalLink,
  Music,
  Timer,
  Cpu,
  Sparkles,
  FileCode,
  FolderDown,
  Layers
} from 'lucide-react';
import { WindowsLogo } from './WindowsLogo';
import { BlobiAvatar } from './BlobiAvatar';
import { 
  ShelfItem, 
  INITIAL_SHELF_ITEMS, 
  filterShelfItems, 
  getCategoryCounts, 
  CategoryFilter 
} from '../data/shelfItems';

interface InteractiveShelfProps {
  onDownloadClick?: () => void;
}

export const InteractiveShelf: React.FC<InteractiveShelfProps> = ({ onDownloadClick }) => {
  const [items, setItems] = useState<ShelfItem[]>(INITIAL_SHELF_ITEMS);
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedCategory, setSelectedCategory] = useState<CategoryFilter>('all');
  const [starredOnly, setStarredOnly] = useState(false);
  const [viewMode, setViewMode] = useState<'grid' | 'cards'>('cards');
  const [activeItemId, setActiveItemId] = useState<string | null>(null);
  const [toastMessage, setToastMessage] = useState<string | null>(null);
  const [currentTime, setCurrentTime] = useState('09:41');
  const [isFocused, setIsFocused] = useState(false);

  const searchInputRef = useRef<HTMLInputElement>(null);
  const shelfRef = useRef<HTMLDivElement>(null);

  // Time sync
  useEffect(() => {
    const updateTime = () => {
      const now = new Date();
      const hours = now.getHours().toString().padStart(2, '0');
      const minutes = now.getMinutes().toString().padStart(2, '0');
      setCurrentTime(`${hours}:${minutes}`);
    };
    updateTime();
    const interval = setInterval(updateTime, 60000);
    return () => clearInterval(interval);
  }, []);

  // Global hotkey: Ctrl+K or / focuses search
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        focusSearch();
      } else if (e.key === '/' && document.activeElement?.tagName !== 'INPUT' && document.activeElement?.tagName !== 'TEXTAREA') {
        e.preventDefault();
        focusSearch();
      } else if (e.key === 'Escape' && isFocused) {
        setSearchQuery('');
        searchInputRef.current?.blur();
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isFocused]);

  const focusSearch = () => {
    shelfRef.current?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    setTimeout(() => {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    }, 250);
  };

  const filteredItems = filterShelfItems(items, searchQuery, selectedCategory, starredOnly);
  const categoryCounts = getCategoryCounts(items);

  const handleInteract = (item: ShelfItem) => {
    setActiveItemId(item.id);
    if (item.category === 'music') {
      setToastMessage(`Now Playing: ${item.title}`);
    } else if (item.category === 'focus') {
      setToastMessage(`Pomodoro timer active: ${item.title}`);
    } else if (item.category === 'shelf') {
      setToastMessage(`Parked file ready to drag: ${item.title}`);
    } else {
      setToastMessage(`Opened widget: ${item.title}`);
    }
    setTimeout(() => setActiveItemId(null), 2500);
    setTimeout(() => setToastMessage(null), 3500);
  };

  const toggleStar = (e: React.MouseEvent, id: string) => {
    e.stopPropagation();
    setItems((prev) =>
      prev.map((item) => (item.id === id ? { ...item, starred: !item.starred } : item))
    );
  };

  return (
    <div ref={shelfRef} className="w-full relative select-none">
      {/* Toast Feedback — Apple iOS Dynamic Island Spring Toast */}
      <AnimatePresence>
        {toastMessage && (
          <motion.div
            initial={{ opacity: 0, y: -14, scale: 0.94 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -10, scale: 0.95 }}
            transition={{ type: 'spring', stiffness: 500, damping: 32 }}
            className="absolute -top-12 left-1/2 -translate-x-1/2 z-50 bg-black/90 backdrop-blur-md text-white text-xs sm:text-sm px-4 py-2 rounded-full shadow-2xl border border-white/20 flex items-center gap-2 pointer-events-none"
          >
            <Check className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
            <span>{toastMessage}</span>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Main Blobi Dynamic Island Showcase Container */}
      <div className="rounded-2xl sm:rounded-3xl bg-zinc-950/95 backdrop-blur-2xl border border-white/20 shadow-[0_20px_50px_rgba(0,0,0,0.6)] overflow-hidden text-white transition-all">
        {/* Top Control Notch Bar */}
        <div className="px-3 sm:px-5 py-3 border-b border-white/10 flex flex-wrap items-center justify-between gap-3 bg-gradient-to-b from-white/[0.08] to-transparent">
          {/* Left Brand Badge */}
          <div className="flex items-center gap-2.5">
            <div className="flex items-center gap-1.5 bg-white/10 hover:bg-white/15 px-2.5 py-1 rounded-lg border border-white/10 transition-colors">
              <WindowsLogo className="w-3.5 h-3.5 fill-white" />
              <BlobiAvatar size="sm" />
              <span className="font-semibold text-xs tracking-tight text-white">Blobi</span>
            </div>
            <span className="hidden lg:inline text-[10px] uppercase font-bold tracking-widest text-zinc-400 bg-zinc-800/80 px-2 py-0.5 rounded-md">
              Dynamic Island
            </span>
          </div>

          {/* Interactive Live Search Input */}
          <div className="flex-1 min-w-[200px] max-w-md relative group">
            <Search className={`w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 transition-colors ${isFocused ? 'text-blue-400' : 'text-zinc-400'}`} />
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              onFocus={() => setIsFocused(true)}
              onBlur={() => setIsFocused(false)}
              placeholder="Search widgets, music, focus, shelf..."
              aria-label="Search Blobi dynamic island modules"
              className="w-full bg-zinc-900/90 hover:bg-zinc-850 focus:bg-zinc-900 border border-white/15 focus:border-blue-500/80 rounded-xl pl-9 pr-16 py-1.5 text-xs text-white placeholder:text-zinc-500 focus:outline-none focus:ring-2 focus:ring-blue-500/30 transition-all shadow-inner"
            />
            {searchQuery ? (
              <button
                onClick={() => setSearchQuery('')}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 p-1 hover:bg-white/10 rounded-md text-zinc-400 hover:text-white transition cursor-pointer"
                title="Clear search"
                aria-label="Clear search"
              >
                <X className="w-3 h-3" />
              </button>
            ) : (
              <div className="absolute right-2.5 top-1/2 -translate-y-1/2 hidden sm:flex items-center gap-1 pointer-events-none">
                <kbd className="text-[10px] bg-white/10 text-zinc-300 font-mono px-1.5 py-0.5 rounded border border-white/10">
                  Ctrl+K
                </kbd>
              </div>
            )}
          </div>

          {/* Category Tabs with Apple Fluid Spring */}
          <div className="hidden md:flex items-center gap-1 overflow-x-auto text-[11px] font-medium py-0.5 scrollbar-none relative">
            {[
              { id: 'all' as const, label: 'Overview', icon: null, count: categoryCounts.all },
              { id: 'home' as const, label: 'Home', icon: Sparkles, count: categoryCounts.home },
              { id: 'music' as const, label: 'Now Playing', icon: Music, count: categoryCounts.music },
              { id: 'focus' as const, label: 'Focus', icon: Timer, count: categoryCounts.focus },
              { id: 'shelf' as const, label: 'Shelf', icon: FolderDown, count: categoryCounts.shelf },
              { id: 'widgets' as const, label: 'Widgets', icon: Layers, count: categoryCounts.widgets },
            ].map((tab) => {
              const isActive = selectedCategory === tab.id;
              const Icon = tab.icon;
              return (
                <button
                  key={tab.id}
                  onClick={() => setSelectedCategory(tab.id)}
                  className={`relative px-2.5 py-1 rounded-lg transition-colors duration-150 cursor-pointer flex items-center gap-1.5 select-none ${
                    isActive ? 'text-black font-semibold' : 'text-zinc-400 hover:text-white hover:bg-white/5'
                  }`}
                >
                  {isActive && (
                    <motion.div
                      layoutId="shelf-active-tab"
                      className="absolute inset-0 bg-white rounded-lg shadow-xs"
                      transition={{ type: 'spring', stiffness: 500, damping: 35 }}
                    />
                  )}
                  {Icon && <Icon className={`w-3 h-3 relative z-10 ${isActive ? 'text-black' : ''}`} />}
                  <span className="relative z-10">{tab.label}</span>
                  <span className={`relative z-10 text-[10px] px-1 rounded ${isActive ? 'bg-black/10 text-black' : 'bg-white/10 text-zinc-300'}`}>
                    {tab.count}
                  </span>
                </button>
              );
            })}
          </div>

          {/* Quick Actions & Windows Tray */}
          <div className="flex items-center gap-2 text-zinc-400">
            <button
              onClick={() => setStarredOnly(!starredOnly)}
              className={`p-1.5 rounded-lg border transition cursor-pointer ${
                starredOnly 
                  ? 'bg-amber-400/20 text-amber-300 border-amber-400/40' 
                  : 'border-white/10 hover:text-white hover:bg-white/10'
              }`}
              title={starredOnly ? 'Showing Favorites Only' : 'Filter Favorites'}
              aria-label="Filter favorites"
            >
              <Star className={`w-3.5 h-3.5 ${starredOnly ? 'fill-amber-400 text-amber-400' : ''}`} />
            </button>

            <button
              onClick={() => setViewMode(viewMode === 'cards' ? 'grid' : 'cards')}
              className="p-1.5 rounded-lg border border-white/10 hover:text-white hover:bg-white/10 transition cursor-pointer"
              title={viewMode === 'cards' ? 'Switch to Compact Grid' : 'Switch to Cards'}
              aria-label="Toggle layout mode"
            >
              {viewMode === 'cards' ? <LayoutGrid className="w-3.5 h-3.5" /> : <List className="w-3.5 h-3.5" />}
            </button>

            {/* Tray indicators */}
            <div className="hidden sm:flex items-center gap-2 pl-2 border-l border-white/10 text-zinc-400 text-xs font-mono">
              <Wifi className="w-3 h-3 text-zinc-400" />
              <Volume2 className="w-3 h-3 text-zinc-400" />
              <span className="text-[11px] text-zinc-300 font-sans font-medium">{currentTime}</span>
            </div>
          </div>
        </div>

        {/* Mobile Category Quick Bar */}
        <div className="flex md:hidden items-center gap-1 px-3 py-2 border-b border-white/10 overflow-x-auto scrollbar-none text-xs">
          {(['all', 'home', 'music', 'focus', 'shelf', 'widgets'] as CategoryFilter[]).map((cat) => (
            <button
              key={cat}
              onClick={() => setSelectedCategory(cat)}
              className={`px-2.5 py-1 rounded-full whitespace-nowrap text-[11px] font-medium transition cursor-pointer ${
                selectedCategory === cat
                  ? 'bg-white text-black font-semibold'
                  : 'bg-white/5 text-zinc-400 hover:text-white'
              }`}
            >
              {cat === 'all' ? 'All' : cat.charAt(0).toUpperCase() + cat.slice(1)} ({categoryCounts[cat]})
            </button>
          ))}
        </div>

        {/* Search Feedback Notice */}
        {searchQuery && (
          <div className="px-4 py-2 bg-blue-500/10 border-b border-blue-500/20 text-xs text-blue-300 flex items-center justify-between">
            <span className="flex items-center gap-1.5">
              <Search className="w-3.5 h-3.5 text-blue-400" />
              Found {filteredItems.length} module{filteredItems.length === 1 ? '' : 's'} matching "{searchQuery}"
            </span>
            <button 
              onClick={() => setSearchQuery('')}
              className="text-xs text-white underline hover:text-blue-200 cursor-pointer"
            >
              Reset search
            </button>
          </div>
        )}

        {/* Dynamic Island Showcase Area */}
        <div className="p-3 sm:p-4 min-h-[220px]">
          {filteredItems.length === 0 ? (
            <div className="py-12 flex flex-col items-center justify-center text-center">
              <BlobiAvatar size="lg" />
              <p className="mt-3 text-sm font-semibold text-white">No modules match "{searchQuery}"</p>
              <p className="text-xs text-zinc-400 mt-1 max-w-sm">
                Try searching for "music", "lyrics", "pomodoro", "claude", "telemetry", or "shelf".
              </p>
              <button
                onClick={() => { setSearchQuery(''); setSelectedCategory('all'); setStarredOnly(false); }}
                className="mt-4 px-4 py-1.5 rounded-full bg-blue-600 hover:bg-blue-500 text-white text-xs font-medium transition cursor-pointer"
              >
                Clear all filters
              </button>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-3 sm:gap-4">
              {filteredItems.map((item) => {
                const isActive = activeItemId === item.id;

                return (
                  <div
                    key={item.id}
                    role="button"
                    tabIndex={0}
                    onClick={() => handleInteract(item)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        handleInteract(item);
                      }
                    }}
                    className={`group relative rounded-xl bg-zinc-900/90 hover:bg-zinc-850 border border-white/10 hover:border-blue-500/50 p-3 sm:p-3.5 flex flex-col justify-between transition-all duration-200 cursor-pointer shadow-lg hover:shadow-blue-500/10 hover:-translate-y-0.5 focus:outline-none focus:ring-2 focus:ring-blue-500/40 ${
                      isActive ? 'border-emerald-400 ring-2 ring-emerald-500/30' : ''
                    }`}
                  >
                    {/* Top row: Type indicator + Star */}
                    <div className="flex items-center justify-between gap-2 mb-2">
                      <div className="flex items-center gap-1.5 text-[11px] text-zinc-400 font-medium">
                        {item.type === 'music' && <Music className="w-3 h-3 text-pink-400" />}
                        {item.type === 'lyrics' && <Music className="w-3 h-3 text-purple-400" />}
                        {item.type === 'focus' && <Timer className="w-3 h-3 text-emerald-400" />}
                        {item.type === 'ai' && <Sparkles className="w-3 h-3 text-amber-400" />}
                        {item.type === 'file' && <FileCode className="w-3 h-3 text-blue-400" />}
                        {item.type === 'telemetry' && <Cpu className="w-3 h-3 text-cyan-400" />}
                        {item.type === 'widget' && <Layers className="w-3 h-3 text-indigo-400" />}
                        <span className="truncate max-w-[120px] font-semibold text-zinc-300">{item.app}</span>
                      </div>
                      <div className="flex items-center gap-1">
                        {item.badge && (
                          <span className="text-[9px] uppercase font-bold tracking-wider px-1.5 py-0.5 rounded bg-white/10 text-zinc-300">
                            {item.badge}
                          </span>
                        )}
                        <button
                          onClick={(e) => toggleStar(e, item.id)}
                          className={`p-1 rounded-md transition ${item.starred ? 'text-amber-400' : 'text-zinc-600 hover:text-zinc-300'}`}
                          aria-label={item.starred ? 'Remove from favorites' : 'Add to favorites'}
                        >
                          <Star className={`w-3 h-3 ${item.starred ? 'fill-amber-400' : ''}`} />
                        </button>
                      </div>
                    </div>

                    {/* Middle preview content */}
                    {item.imageUrl ? (
                      <div className="my-1.5 rounded-lg overflow-hidden border border-white/10 relative h-24 bg-zinc-950">
                        <img 
                          src={item.imageUrl} 
                          alt={item.title} 
                          className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300" 
                        />
                        <div className="absolute inset-0 bg-gradient-to-t from-black/80 via-transparent to-transparent flex items-end p-2">
                          <span className="text-[11px] font-bold text-white truncate">{item.title}</span>
                        </div>
                      </div>
                    ) : (
                      <div className="my-1.5">
                        <h4 className="text-xs font-semibold text-white group-hover:text-blue-300 transition-colors line-clamp-1">
                          {item.title}
                        </h4>
                        <p className="text-[11px] text-zinc-400 mt-1 line-clamp-2 leading-relaxed">
                          {item.snippet}
                        </p>
                      </div>
                    )}

                    {/* Quick Stats Pill Row */}
                    {item.stats && (
                      <div className="flex items-center gap-1.5 my-2">
                        {item.stats.map((s) => (
                          <div key={s.label} className="flex-1 bg-white/5 rounded-md px-1.5 py-1 text-center border border-white/5">
                            <div className="text-[9px] text-zinc-500 uppercase">{s.label}</div>
                            <div className="text-[10px] font-bold text-zinc-200 truncate">{s.value}</div>
                          </div>
                        ))}
                      </div>
                    )}

                    {/* Bottom Metadata & Interactive action */}
                    <div className="pt-2 border-t border-white/10 mt-auto flex items-center justify-between text-[10px] text-zinc-400">
                      <span className="text-zinc-400">{item.timeAgo}</span>
                      <div className="flex items-center gap-1 text-blue-400 group-hover:text-blue-300 font-medium">
                        {isActive ? (
                          <span className="flex items-center gap-1 text-emerald-400 font-semibold animate-pulse">
                            <Check className="w-3 h-3" /> Active!
                          </span>
                        ) : (
                          <span className="flex items-center gap-1 opacity-80 group-hover:opacity-100 transition-opacity">
                            Click to launch
                          </span>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Bottom Status bar */}
        <div className="px-4 py-2 border-t border-white/10 bg-black/40 flex items-center justify-between text-[11px] text-zinc-400">
          <div className="flex items-center gap-2">
            <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
            <span className="text-zinc-300 font-medium">Blobi Dynamic Island Windows Engine Active</span>
            <span className="text-zinc-400 hidden sm:inline">•</span>
            <span className="text-zinc-400 hidden sm:inline">Hotkey: Windows + Shift + V or Hover Top Notch</span>
          </div>
          {onDownloadClick && (
            <button
              onClick={onDownloadClick}
              className="text-blue-400 hover:text-blue-300 font-medium flex items-center gap-1 transition cursor-pointer"
            >
              <span>Download Blobi</span>
              <ExternalLink className="w-3 h-3" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
