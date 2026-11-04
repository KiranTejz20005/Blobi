export type BlobiCategory = 'home' | 'music' | 'focus' | 'shelf' | 'widgets';
export type CategoryFilter = 'all' | BlobiCategory;

export interface ShelfItem {
  id: string;
  title: string;
  subtitle: string;
  snippet: string;
  fullContent: string;
  category: BlobiCategory;
  app: string;
  badge?: string;
  timeAgo: string;
  starred: boolean;
  type: 'music' | 'focus' | 'ai' | 'file' | 'telemetry' | 'widget' | 'lyrics';
  imageUrl?: string;
  stats?: { label: string; value: string }[];
  accentColor?: string;
}

export const INITIAL_SHELF_ITEMS: ShelfItem[] = [
  {
    id: 'now-playing-m83',
    title: 'Midnight City — M83',
    subtitle: 'Now Playing · Hurry Up, We’re Dreaming',
    snippet: '02:41 / 04:03 · Spotify · 48kHz Lossless · Live Lyrics synced via LRCLIB',
    fullContent: 'Now Playing: Midnight City by M83 on Spotify. Track time 02:41 of 04:03. Synchronized lyrics line active: "Waiting in a car, waiting for a ride in the dark..."',
    category: 'music',
    app: 'Spotify',
    badge: 'Now Playing',
    timeAgo: 'Live',
    starred: true,
    type: 'music',
    imageUrl: 'https://images.unsplash.com/photo-1614613535308-eb5fbd3d2c17?w=600&auto=format&fit=crop&q=80',
    stats: [
      { label: 'Time', value: '02:41' },
      { label: 'Quality', value: 'Lossless' },
      { label: 'Lyrics', value: 'Synced' },
    ],
    accentColor: '#3b82f6',
  },
  {
    id: 'focus-pomodoro-sprint',
    title: '25m Deep Work Sprint',
    subtitle: 'Pomodoro Timer · Interval 3 of 4',
    snippet: '18:42 remaining · Current task: "Refactor compiler AST & parser". DND enabled.',
    fullContent: 'Focus Session: 25-minute Pomodoro Sprint. 18 minutes 42 seconds remaining. Active task: Refactor compiler AST. Notifications silenced.',
    category: 'focus',
    app: 'Blobi Focus',
    badge: 'In Progress',
    timeAgo: '18m left',
    starred: true,
    type: 'focus',
    stats: [
      { label: 'Timer', value: '18:42' },
      { label: 'Session', value: '3 / 4' },
      { label: 'Status', value: 'DND On' },
    ],
    accentColor: '#10b981',
  },
  {
    id: 'ai-agent-telemetry',
    title: 'Claude Code Agent',
    subtitle: 'AI Coding Companion · Autonomous Run',
    snippet: 'Thinking orb active · Synthesizing unit tests for auth middleware · 1,420 tokens used',
    fullContent: 'Claude Code Agent status: Running. Thinking orb active. Telemetry: 1,420 tokens streamed, 0 errors. Target: /src/auth/middleware.ts.',
    category: 'home',
    app: 'Claude Code',
    badge: 'Agent Active',
    timeAgo: 'Just now',
    starred: true,
    type: 'ai',
    imageUrl: 'https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?w=600&auto=format&fit=crop&q=80',
    stats: [
      { label: 'Tokens', value: '1.4k' },
      { label: 'Orb', value: 'Thinking' },
      { label: 'Mode', value: 'Auto' },
    ],
    accentColor: '#8b5cf6',
  },
  {
    id: 'shelf-hero-wireframe',
    title: 'Design-Mockup-v2.png',
    subtitle: 'Desktop Shelf · Temporary Parked File',
    snippet: 'PNG Image · 2.4 MB · Dropped from Figma · Drag directly into Slack or VS Code',
    fullContent: 'Desktop Shelf file: Design-Mockup-v2.png. 2.4 MB high-resolution image asset. Ready to drag and drop into any Windows application.',
    category: 'shelf',
    app: 'Desktop Shelf',
    badge: 'Parked File',
    timeAgo: '4 min ago',
    starred: false,
    type: 'file',
    imageUrl: 'https://images.unsplash.com/photo-1550745165-9bc0b252726f?w=600&auto=format&fit=crop&q=80',
    stats: [
      { label: 'Format', value: 'PNG' },
      { label: 'Size', value: '2.4 MB' },
      { label: 'Action', value: 'Drag Drop' },
    ],
    accentColor: '#f59e0b',
  },
  {
    id: 'hardware-telemetry-widget',
    title: 'Hardware Telemetry',
    subtitle: 'System Monitor · Windows 11',
    snippet: 'CPU 14% (3.8 GHz) · GPU 32% (48°C) · RAM 7.4 / 32 GB · Battery 96% Plugged',
    fullContent: 'Hardware Telemetry Widget: CPU 14% utilization, GPU 32% load at 48°C, RAM 7.4 GB utilized out of 32 GB. Battery status: AC power connected.',
    category: 'widgets',
    app: 'Blobi System',
    badge: '31 Widgets',
    timeAgo: 'Real-time',
    starred: true,
    type: 'telemetry',
    stats: [
      { label: 'CPU', value: '14%' },
      { label: 'RAM', value: '7.4 GB' },
      { label: 'GPU', value: '48°C' },
    ],
    accentColor: '#06b6d4',
  },
  {
    id: 'lrclib-lyrics-synced',
    title: 'Real-Time Lyrics (LRCLIB)',
    subtitle: 'Synchronized Line-by-Line',
    snippet: '"Waiting in a car, waiting for a ride in the dark..." Smooth line transition.',
    fullContent: 'Real-Time Lyrics powered by LRCLIB API. Smooth animated karaoke line highlight synced to sub-millisecond audio timestamps.',
    category: 'music',
    app: 'LRCLIB',
    badge: 'Pro Audio',
    timeAgo: 'Live',
    starred: true,
    type: 'lyrics',
    imageUrl: 'https://images.unsplash.com/photo-1511671782779-c97d3d27a1d4?w=600&auto=format&fit=crop&q=80',
    stats: [
      { label: 'Sync', value: 'Accurate' },
      { label: 'Source', value: 'LRCLIB' },
      { label: 'Lines', value: '38' },
    ],
    accentColor: '#ec4899',
  },
  {
    id: 'satellite-island-capsule',
    title: 'Dynamic Satellite Capsule',
    subtitle: 'Dual Satellite Multitasking',
    snippet: 'Detached satellite island showing Blender 3D background render progress at 78%',
    fullContent: 'Dynamic Satellite Islands: Multitasking capsule detaches from the main notch to present secondary tasks without overcrowding.',
    category: 'home',
    app: 'Satellite',
    badge: 'Satellite',
    timeAgo: 'Active',
    starred: false,
    type: 'ai',
    stats: [
      { label: 'Task', value: 'Blender' },
      { label: 'Progress', value: '78%' },
      { label: 'Island', value: 'Right' },
    ],
    accentColor: '#6366f1',
  },
  {
    id: 'world-clock-widget',
    title: 'Global Team Timezones',
    subtitle: 'World Clock Widget',
    snippet: 'San Francisco 02:41 · London 10:41 · Bengaluru 15:11 · Tokyo 19:41',
    fullContent: 'World Clock Desktop Widget: Track time across key remote offices. Shows real-time daylight offsets and meeting overlaps.',
    category: 'widgets',
    app: 'Clock Widget',
    badge: 'Productivity',
    timeAgo: 'Synced',
    starred: false,
    type: 'widget',
    stats: [
      { label: 'SF', value: '02:41' },
      { label: 'LON', value: '10:41' },
      { label: 'TYO', value: '19:41' },
    ],
    accentColor: '#14b8a6',
  },
  {
    id: 'shelf-code-snippet',
    title: 'useDynamicIsland.ts',
    subtitle: 'Desktop Shelf · Code Clip',
    snippet: 'TypeScript hook for dynamic notch expansion, spring physics, and acrylic blur states',
    fullContent: 'const { isExpanded, currentPill, setSpring } = useDynamicIsland({ damping: 24, stiffness: 220 });',
    category: 'shelf',
    app: 'VS Code',
    badge: 'Snippet',
    timeAgo: '12 min ago',
    starred: true,
    type: 'file',
    stats: [
      { label: 'Language', value: 'TypeScript' },
      { label: 'Lines', value: '42' },
      { label: 'Physics', value: 'Spring' },
    ],
    accentColor: '#3b82f6',
  },
  {
    id: 'quick-notes-widget',
    title: 'Quick Scratchpad',
    subtitle: 'Notepad Widget',
    snippet: '• Fix LRCLIB cache expiry\n• Verify Windows 11 acrylic fallback on battery saver',
    fullContent: 'Quick Scratchpad Widget: Store temporary notes and action items right in your floating notch. One keystroke away.',
    category: 'widgets',
    app: 'Notes',
    badge: 'Notes',
    timeAgo: '1 hr ago',
    starred: false,
    type: 'widget',
    stats: [
      { label: 'Items', value: '2' },
      { label: 'Sync', value: 'Local' },
      { label: 'HotKey', value: 'Win+I' },
    ],
    accentColor: '#eab308',
  },
  {
    id: 'cursor-agent-companion',
    title: 'Cursor Composer Agent',
    subtitle: 'AI Coding Companion',
    snippet: 'Composing migration script · 8 files modified · 0 syntax errors detected',
    fullContent: 'Cursor AI companion telemetry in BlobiBar. Displays active model, file edits, and completion notification.',
    category: 'home',
    app: 'Cursor',
    badge: 'Composer',
    timeAgo: '3 min ago',
    starred: true,
    type: 'ai',
    imageUrl: 'https://images.unsplash.com/photo-1526374965328-7f61d4dc18c5?w=600&auto=format&fit=crop&q=80',
    stats: [
      { label: 'Files', value: '8' },
      { label: 'Diff', value: '+140 / -22' },
      { label: 'State', value: 'Done' },
    ],
    accentColor: '#a855f7',
  },
  {
    id: 'weather-widget',
    title: 'Seattle Weather & Forecast',
    subtitle: 'Weather Widget',
    snippet: '18°C Partly Sunny · Humidity 58% · Wind 8 km/h NW · AQI 22 Excellent',
    fullContent: 'Weather & Air Quality Widget: Instant top-notch weather glance with rain alerts and hourly temperature curve.',
    category: 'widgets',
    app: 'Weather',
    badge: 'System',
    timeAgo: 'Updated',
    starred: false,
    type: 'widget',
    stats: [
      { label: 'Temp', value: '18°C' },
      { label: 'AQI', value: '22' },
      { label: 'Forecast', value: 'Clear' },
    ],
    accentColor: '#0ea5e9',
  }
];

export function filterShelfItems(
  items: ShelfItem[],
  query: string,
  category: CategoryFilter = 'all',
  starredOnly: boolean = false
): ShelfItem[] {
  const cleanQuery = query.toLowerCase().trim();

  return items.filter((item) => {
    if (starredOnly && !item.starred) return false;
    if (category !== 'all' && item.category !== category) return false;

    if (!cleanQuery) return true;

    const inTitle = item.title.toLowerCase().includes(cleanQuery);
    const inSubtitle = item.subtitle.toLowerCase().includes(cleanQuery);
    const inSnippet = item.snippet.toLowerCase().includes(cleanQuery);
    const inFullContent = item.fullContent.toLowerCase().includes(cleanQuery);
    const inApp = item.app.toLowerCase().includes(cleanQuery);
    const inBadge = item.badge?.toLowerCase().includes(cleanQuery);

    return inTitle || inSubtitle || inSnippet || inFullContent || inApp || inBadge;
  });
}

export function getCategoryCounts(items: ShelfItem[]) {
  return {
    all: items.length,
    home: items.filter((i) => i.category === 'home').length,
    music: items.filter((i) => i.category === 'music').length,
    focus: items.filter((i) => i.category === 'focus').length,
    shelf: items.filter((i) => i.category === 'shelf').length,
    widgets: items.filter((i) => i.category === 'widgets').length,
  };
}
