export interface FAQItem {
  id: string;
  question: string;
  answer: string;
}

export const FAQS: FAQItem[] = [
  {
    id: "what-is-blobi",
    question: "What is Blobi?",
    answer: "Blobi brings an Apple Dynamic Island-inspired experience to Windows 10 and Windows 11, giving you quick access to media controls, focus sessions, AI coding companion activity, files, and desktop widgets in a beautifully animated floating notch."
  },
  {
    id: "windows-compatibility",
    question: "Does Blobi work on Windows 10 and Windows 11?",
    answer: "Yes. Blobi is natively built for 64-bit Windows 10 (version 1903 or later) and Windows 11, featuring lightweight WinUI rendering, hardware acceleration, and seamless display scaling."
  },
  {
    id: "is-blobi-free",
    question: "Is Blobi free?",
    answer: "Yes. Blobi offers a generous Free Edition with essential functionality, including Matte Charcoal styling, standard media controls, essential widgets, and single pill display. Lifetime Pro unlocks additional themes, 31 widgets, live lyrics, dual satellite islands, and multi-PC management."
  },
  {
    id: "subscription",
    question: "Is Lifetime Pro a subscription?",
    answer: "No. Lifetime Pro is sold as a one-time purchase. There are no monthly subscriptions, recurring fees, or surprise renewal bills."
  },
  {
    id: "pro-features",
    question: "What is included in Lifetime Pro?",
    answer: "Lifetime Pro unlocks Live Frosted Glass Acrylic blur, rich album artwork, line-synchronized lyrics via LRCLIB, dual Satellite Islands, unlimited Home complications, real-time AI coding agent thinking orbs & token telemetry, all 31 desktop widgets, and up to 3 concurrent PC activations."
  },
  {
    id: "ai-agents",
    question: "Does Blobi support Claude Code, Cursor, and Codex?",
    answer: "Blobi is designed to display supported AI coding agent activity from tools including Claude Code, Cursor, and Codex through companion activity indicators, thinking orbs, and supported agent status hooks."
  },
  {
    id: "privacy-telemetry",
    question: "Does Blobi collect my personal data?",
    answer: "No. Blobi is built on local-first privacy with zero telemetry. Your tasks, Pomodoro history, shelf files, and widget configurations remain 100% on your local Windows PC in %APPDATA%. Any cloud features (like lyric lookups) require explicit network opt-ins."
  },
  {
    id: "gaming-fullscreen",
    question: "Does Blobi work while gaming?",
    answer: "Yes. Blobi automatically hides and throttles its rendering engine when exclusive or borderless fullscreen applications (such as games or video editors) are detected, ensuring zero interference with FPS or system performance."
  },
  {
    id: "device-activation",
    question: "How many PCs can I activate?",
    answer: "The Free Edition supports 1 Windows PC. Lifetime Pro allows activation on up to 3 concurrently activated Windows PCs per license."
  },
  {
    id: "offline-grace",
    question: "What happens when I go offline?",
    answer: "Blobi supports a 7-day offline grace period for Pro entitlements using locally encrypted entitlement cache, so your Dynamic Island functions uninterrupted even during travel or network outages."
  },
  {
    id: "manage-devices",
    question: "Can I manage my devices?",
    answer: "Yes. Lifetime Pro users can view registered machines and remotely unbind old or inactive Windows PCs at any time through our customer license portal."
  },
  {
    id: "store-availability",
    question: "Can I buy Blobi through Microsoft Store?",
    answer: "Blobi supports direct website purchasing through Dodo Payments and a Microsoft Store entitlement provider. Both pathways grant full license keys with instant activation."
  },
  {
    id: "customization",
    question: "Can I customize the notch?",
    answer: "Yes. Blobi supports customizable Home complications, theme switching (Matte Charcoal vs Live Frosted Acrylic), display targeting across monitors, and custom top-edge horizontal alignment."
  }
];

export const PRICING_CONFIG = {
  freePrice: 0,
  earlyBirdPrice: 99,
  standardPrice: 399,
  currencySymbol: "₹",
  totalOfferSpots: 25,
  currentQueueClaimed: 20,
  spotsLeft: 5,
};

export interface PricingTier {
  id: string;
  name: string;
  badge?: string;
  priceFormatted: string;
  originalPriceFormatted?: string;
  description: string;
  devices: number;
  features: string[];
  ctaText: string;
  popular?: boolean;
}

export const PRICING_TIERS: PricingTier[] = [
  {
    id: "free",
    name: "Free Edition",
    priceFormatted: "Free Forever",
    description: "Essential Dynamic Island experience for your primary Windows PC.",
    devices: 1,
    features: [
      "Matte Charcoal notch appearance",
      "Standard media controls & track info",
      "Single Dynamic Island pill",
      "Up to 3 Home complications",
      "Standard AI Companion mascot",
      "Essential Widgets (Clock, Notes, Battery)",
      "1 Windows PC activation",
      "Local-first privacy & zero telemetry"
    ],
    ctaText: "Download Free"
  },
  {
    id: "pro",
    name: "Lifetime Pro",
    badge: "₹99 Early-Bird (First 25 Users)",
    priceFormatted: "₹99",
    originalPriceFormatted: "₹399",
    description: "Complete Dynamic Island power tools, all 31 widgets, and dual satellite islands.",
    devices: 3,
    popular: true,
    features: [
      "Live Frosted Glass Acrylic theme",
      "Rich media artwork & line-by-line lyrics (LRCLIB)",
      "Dual Satellite Islands for background tasks",
      "Unlimited Home complications",
      "Real-time AI agent thinking orbs & token telemetry",
      "All 31 desktop widgets unlocked",
      "Desktop Shelf with drag-and-drop file parking",
      "Up to 3 concurrent Windows PCs",
      "7-day offline grace period",
      "Remote device management portal",
      "Lifetime updates included"
    ],
    ctaText: "Get Lifetime Pro"
  }
];

export const AUDIENCE_PERSONAS = [
  {
    title: "Developers",
    icon: "code",
    description: "Keep coding agents, focus sessions, and system activity close while building without constant window switching."
  },
  {
    title: "AI Power Users",
    icon: "sparkles",
    description: "See supported AI coding agent activity (Claude Code, Cursor, Codex) directly from your floating notch."
  },
  {
    title: "Students",
    icon: "book-open",
    description: "Stay focused with Pomodoro sessions, tasks, unit converters, and quick-access desktop widgets."
  },
  {
    title: "Creators",
    icon: "palette",
    description: "Keep files, temporary screenshots, media controls, and color tools close at hand on the Shelf."
  },
  {
    title: "Productivity Enthusiasts",
    icon: "briefcase",
    description: "Build a personalized desktop workspace that keeps critical information and widgets within immediate reach."
  },
  {
    title: "Multitaskers",
    icon: "layers",
    description: "Keep multiple background activities accessible via dual satellite islands without cluttering your desktop."
  }
];

export interface BlobiFeature {
  id: string;
  title: string;
  subtitle: string;
  description: string;
  tag: string;
  visualType: 'notch' | 'music' | 'lyrics' | 'focus' | 'ai' | 'satellite' | 'shelf' | 'companion' | 'widgets' | 'telemetry' | 'customization' | 'multimonitor';
}

export const BLOBI_FEATURES: BlobiFeature[] = [
  {
    id: "dynamic-island",
    title: "Your desktop, at a glance.",
    subtitle: "Dynamic Island for Windows",
    description: "A beautifully animated floating notch that expands when you need it and quietly stays out of your way when you don’t. Native Windows 10 and 11 animations with buttery smooth frame rates.",
    tag: "Core Experience",
    visualType: "notch"
  },
  {
    id: "now-playing",
    title: "Your music lives here.",
    subtitle: "Now Playing Controls",
    description: "Control your music without switching windows. View album artwork, track information, playback controls, and synchronized lyrics right from the floating notch across Spotify, Apple Music, and Windows media sessions.",
    tag: "Media",
    visualType: "music"
  },
  {
    id: "real-time-lyrics",
    title: "Every lyric, right on time.",
    subtitle: "Real-Time Synchronized Lyrics",
    description: "Follow synchronized lyrics directly inside Blobi while your music plays, with smooth line-by-line transitions powered by LRCLIB integration.",
    tag: "Pro Audio",
    visualType: "lyrics"
  },
  {
    id: "focus-pomodoro",
    title: "Find your flow. Stay in it.",
    subtitle: "Focus & Pomodoro Timer",
    description: "Run focused Pomodoro sessions, keep your next task visible, track completed sessions, and celebrate when your focus interval ends—all right at the top of your desktop.",
    tag: "Productivity",
    visualType: "focus"
  },
  {
    id: "ai-companion",
    title: "Your AI agents. Always in sight.",
    subtitle: "AI Coding Companion",
    description: "Keep an eye on coding agents such as Claude Code, Cursor, and Codex through Blobi's companion activity indicators, thinking orbs, and supported agent integrations.",
    tag: "AI Telemetry",
    visualType: "ai"
  },
  {
    id: "satellite-islands",
    title: "Multitasking, without the clutter.",
    subtitle: "Dynamic Satellite Islands",
    description: "When supported background activities run together, satellite capsules detach to keep individual contexts accessible without crowding the main notch.",
    tag: "Pro Multitasking",
    visualType: "satellite"
  },
  {
    id: "desktop-shelf",
    title: "Your files. One quick drop away.",
    subtitle: "Desktop Shelf",
    description: "Temporarily park files, screenshots, images, and code snippets on the Shelf. Retrieve them and drag them into the apps where you need them without cluttering your desktop wallpaper.",
    tag: "Workflow",
    visualType: "shelf"
  },
  {
    id: "companion-pet",
    title: "A little companion for your everyday.",
    subtitle: "Blobi Companion Mascot",
    description: "Choose a companion that reacts to your focus sessions, tasks, and desktop activity with lively expressions and playful animations.",
    tag: "Delight",
    visualType: "companion"
  },
  {
    id: "desktop-widgets",
    title: "Your favorite tools, always within reach.",
    subtitle: "31 Desktop Widgets",
    description: "Build your own desktop workspace with a curated collection of productivity, hardware telemetry, and everyday system tools.",
    tag: "31 Widgets",
    visualType: "widgets"
  },
  {
    id: "system-telemetry",
    title: "Know your system at a glance.",
    subtitle: "Hardware Telemetry",
    description: "Keep CPU, GPU, memory, disk activity, battery, and network information close while you code, game, or create.",
    tag: "Hardware",
    visualType: "telemetry"
  },
  {
    id: "customization",
    title: "Make the notch yours.",
    subtitle: "Themes & Layout",
    description: "Choose between Matte Charcoal and Live Frosted Glass Acrylic, customize Home cards, adjust notch placement, and configure how Blobi fits your display.",
    tag: "Customization",
    visualType: "customization"
  },
  {
    id: "multi-monitor",
    title: "Fits the way you work.",
    subtitle: "Multi-Monitor Support",
    description: "Choose your primary display and position Blobi exactly where it works best across multi-screen workstation setups.",
    tag: "Multi-Screen",
    visualType: "multimonitor"
  }
];

export const PRODUCT_ATTRIBUTES = [
  { label: "Windows 10 & 11", subtext: "Native 64-bit", icon: "windows" },
  { label: "Free Forever", subtext: "No Credit Card", icon: "gift" },
  { label: "Lifetime License", subtext: "One-Time ₹99", icon: "shield" },
  { label: "Local-First Privacy", subtext: "Zero Telemetry", icon: "lock" }
];

export const MEDIA_ASSETS = {
  // Official Blobi application icon
  appIcon: "/assets/aistudio/Glossy_Blue_Blob_Notch_Mascot_213428ad.png",
  // Windows 11 dark Bloom wallpaper
  windowsBloomBg: "https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?q=80&w=2160&auto=format&fit=crop",
};
