/**
 * Blobi Theme System
 * Supports Catppuccin (Mocha, Macchiato, Latte), Tokyo Night, Nord, Dracula, Rosé Pine, and Apple Dark.
 */

export type ThemeId =
  | 'apple-dark'
  | 'catppuccin-mocha'
  | 'catppuccin-macchiato'
  | 'catppuccin-latte'
  | 'tokyo-night'
  | 'nord'
  | 'dracula'
  | 'rose-pine'

export interface ThemeColors {
  blue: string
  green: string
  red: string
  orange: string
  yellow: string
  purple: string
  teal: string
  pink: string
  indigo: string
}

export interface ThemeDefinition {
  id: ThemeId
  name: string
  family: 'Catppuccin' | 'Tokyo Night' | 'Nord' | 'Dracula' | 'Rosé Pine' | 'Apple'
  description: string
  isLight?: boolean
  notchBg: string
  earBg: string
  cardBg: string
  cardHover: string
  cardBgTint: string
  cardHoverTint: string
  cardBorder: string
  textPrimary: string
  textSecondary: string
  dockActiveBg: string
  dockActiveText: string
  swatch: [string, string, string, string] // [base, accent1, accent2, accent3]
  colors: ThemeColors
}

export const THEMES: Record<ThemeId, ThemeDefinition> = {
  'apple-dark': {
    id: 'apple-dark',
    name: 'Apple Dark',
    family: 'Apple',
    description: 'Pure obsidian black and official Apple iOS 18 system palette',
    notchBg: '#000000',
    earBg: '#000000',
    cardBg: '#18181a',
    cardHover: '#212123',
    cardBgTint: '#1c1c1e',
    cardHoverTint: '#252527',
    cardBorder: 'rgba(255, 255, 255, 0.08)',
    textPrimary: '#ffffff',
    textSecondary: 'rgba(255, 255, 255, 0.65)',
    dockActiveBg: '#ffffff',
    dockActiveText: '#000000',
    swatch: ['#000000', '#0a84ff', '#bf5af2', '#34c759'],
    colors: {
      blue: '#0a84ff',
      green: '#34c759',
      red: '#ff453a',
      orange: '#ff9500',
      yellow: '#ffd60a',
      purple: '#bf5af2',
      teal: '#64d2ff',
      pink: '#ff375f',
      indigo: '#5e5ce6',
    },
  },

  'catppuccin-mocha': {
    id: 'catppuccin-mocha',
    name: 'Mocha',
    family: 'Catppuccin',
    description: 'Soothing dark pastel palette with deep blue undertones',
    notchBg: '#181825', // Mantle
    earBg: '#11111b',   // Crust
    cardBg: '#1e1e2e',  // Base
    cardHover: '#313244', // Surface0
    cardBgTint: '#252538',
    cardHoverTint: '#383a52',
    cardBorder: 'rgba(205, 214, 244, 0.1)',
    textPrimary: '#cdd6f4',
    textSecondary: '#a6adc8',
    dockActiveBg: '#89b4fa',
    dockActiveText: '#11111b',
    swatch: ['#1e1e2e', '#89b4fa', '#cba6f7', '#a6e3a1'],
    colors: {
      blue: '#89b4fa',
      green: '#a6e3a1',
      red: '#f38ba8',
      orange: '#fab387',
      yellow: '#f9e2af',
      purple: '#cba6f7',
      teal: '#94e2d5',
      pink: '#f5c2e7',
      indigo: '#b4befe',
    },
  },

  'catppuccin-macchiato': {
    id: 'catppuccin-macchiato',
    name: 'Macchiato',
    family: 'Catppuccin',
    description: 'Cozy medium dark pastel aesthetic',
    notchBg: '#1e2030', // Mantle
    earBg: '#181926',   // Crust
    cardBg: '#24273a',  // Base
    cardHover: '#363a4f', // Surface0
    cardBgTint: '#2b2f44',
    cardHoverTint: '#40445e',
    cardBorder: 'rgba(202, 211, 245, 0.1)',
    textPrimary: '#cad3f5',
    textSecondary: '#a5adcb',
    dockActiveBg: '#8aadf4',
    dockActiveText: '#181926',
    swatch: ['#24273a', '#8aadf4', '#c6a0f6', '#a6da95'],
    colors: {
      blue: '#8aadf4',
      green: '#a6da95',
      red: '#ed8796',
      orange: '#f5a97f',
      yellow: '#eed49f',
      purple: '#c6a0f6',
      teal: '#8bd5ca',
      pink: '#f5bde6',
      indigo: '#b7bdf8',
    },
  },

  'catppuccin-latte': {
    id: 'catppuccin-latte',
    name: 'Latte',
    family: 'Catppuccin',
    description: 'Warm, airy light pastel theme',
    isLight: true,
    notchBg: '#e6e9ef', // Mantle
    earBg: '#dce0e8',   // Crust
    cardBg: '#eff1f5',  // Base
    cardHover: '#e2e5ec', // Slightly deeper
    cardBgTint: '#e8ecf4',
    cardHoverTint: '#dbe0ea',
    cardBorder: 'rgba(76, 79, 105, 0.12)',
    textPrimary: '#4c4f69',
    textSecondary: '#6c6f85',
    dockActiveBg: '#1e66f5',
    dockActiveText: '#ffffff',
    swatch: ['#eff1f5', '#1e66f5', '#8839ef', '#40a02b'],
    colors: {
      blue: '#1e66f5',
      green: '#40a02b',
      red: '#d20f39',
      orange: '#fe640b',
      yellow: '#df8e1d',
      purple: '#8839ef',
      teal: '#179299',
      pink: '#ea76cb',
      indigo: '#7287fd',
    },
  },

  'tokyo-night': {
    id: 'tokyo-night',
    name: 'Tokyo Night',
    family: 'Tokyo Night',
    description: 'Clean neon city lights on dark midnight streets',
    notchBg: '#16161e',
    earBg: '#13141c',
    cardBg: '#1a1b26',
    cardHover: '#24283b',
    cardBgTint: '#202334',
    cardHoverTint: '#2a3048',
    cardBorder: 'rgba(122, 162, 247, 0.12)',
    textPrimary: '#c0caf5',
    textSecondary: '#9aa5ce',
    dockActiveBg: '#7aa2f7',
    dockActiveText: '#16161e',
    swatch: ['#1a1b26', '#7aa2f7', '#bb9af7', '#9ece6a'],
    colors: {
      blue: '#7aa2f7',
      green: '#9ece6a',
      red: '#f7768e',
      orange: '#ff9e64',
      yellow: '#e0af68',
      purple: '#bb9af7',
      teal: '#7dcfff',
      pink: '#ff007c',
      indigo: '#7dcfff',
    },
  },

  'nord': {
    id: 'nord',
    name: 'Nord',
    family: 'Nord',
    description: 'Arctic, north-bluish minimalist palette',
    notchBg: '#242933',
    earBg: '#1f232a',
    cardBg: '#2e3440',
    cardHover: '#3b4252',
    cardBgTint: '#343b48',
    cardHoverTint: '#434c5e',
    cardBorder: 'rgba(216, 222, 233, 0.1)',
    textPrimary: '#eceff4',
    textSecondary: '#d8dee9',
    dockActiveBg: '#88c0d0',
    dockActiveText: '#242933',
    swatch: ['#2e3440', '#88c0d0', '#81a1c1', '#a3be8c'],
    colors: {
      blue: '#88c0d0',
      green: '#a3be8c',
      red: '#bf616a',
      orange: '#d08770',
      yellow: '#ebcb8b',
      purple: '#b48ead',
      teal: '#8fbcbb',
      pink: '#b48ead',
      indigo: '#5e81ac',
    },
  },

  'dracula': {
    id: 'dracula',
    name: 'Dracula',
    family: 'Dracula',
    description: 'Iconic dark theme with vibrant contrasting accents',
    notchBg: '#21222c',
    earBg: '#191a21',
    cardBg: '#282a36',
    cardHover: '#383a59',
    cardBgTint: '#303342',
    cardHoverTint: '#44475a',
    cardBorder: 'rgba(189, 147, 249, 0.15)',
    textPrimary: '#f8f8f2',
    textSecondary: '#bfbfbf',
    dockActiveBg: '#bd93f9',
    dockActiveText: '#21222c',
    swatch: ['#282a36', '#bd93f9', '#50fa7b', '#ff79c6'],
    colors: {
      blue: '#6272a4',
      green: '#50fa7b',
      red: '#ff5555',
      orange: '#ffb86c',
      yellow: '#f1fa8c',
      purple: '#bd93f9',
      teal: '#8be9fd',
      pink: '#ff79c6',
      indigo: '#bd93f9',
    },
  },

  'rose-pine': {
    id: 'rose-pine',
    name: 'Rosé Pine',
    family: 'Rosé Pine',
    description: 'All natural pine, faux fur, and delicate rose water',
    notchBg: '#15131e',
    earBg: '#100e17',
    cardBg: '#191724',
    cardHover: '#26233a',
    cardBgTint: '#211e2f',
    cardHoverTint: '#2f2b47',
    cardBorder: 'rgba(235, 188, 186, 0.12)',
    textPrimary: '#e0def4',
    textSecondary: '#908caa',
    dockActiveBg: '#ebbcba',
    dockActiveText: '#15131e',
    swatch: ['#191724', '#ebbcba', '#c4a7e7', '#31748f'],
    colors: {
      blue: '#31748f',
      green: '#9ccfd8',
      red: '#eb6f92',
      orange: '#f6c177',
      yellow: '#f6c177',
      purple: '#c4a7e7',
      teal: '#56949f',
      pink: '#ebbcba',
      indigo: '#c4a7e7',
    },
  },
}

export const THEME_LIST = Object.values(THEMES)

/**
 * Applies a theme's CSS variables to the document element.
 */
export function applyTheme(themeId: ThemeId = 'apple-dark'): void {
  if (typeof document === 'undefined') return
  const theme = THEMES[themeId] ?? THEMES['apple-dark']
  const root = document.documentElement

  root.style.setProperty('--notch-bg', theme.notchBg)
  root.style.setProperty('--notch-ear', theme.earBg)
  root.style.setProperty('--card-bg', theme.cardBg)
  root.style.setProperty('--card-hover', theme.cardHover)
  root.style.setProperty('--card-bg-tint', theme.cardBgTint)
  root.style.setProperty('--card-hover-tint', theme.cardHoverTint)
  root.style.setProperty('--card-border', theme.cardBorder)
  root.style.setProperty('--text-primary', theme.textPrimary)
  root.style.setProperty('--text-secondary', theme.textSecondary)
  root.style.setProperty('--dock-active-bg', theme.dockActiveBg)
  root.style.setProperty('--dock-active-text', theme.dockActiveText)

  root.style.setProperty('--color-ios-blue', theme.colors.blue)
  root.style.setProperty('--color-ios-green', theme.colors.green)
  root.style.setProperty('--color-ios-red', theme.colors.red)
  // Fill for white text: Apple keeps a darker red; other themes darken the accent.
  root.style.setProperty(
    '--color-ios-red-fill',
    theme.id === 'apple-dark' ? '#d70015' : `color-mix(in srgb, ${theme.colors.red} 78%, black)`,
  )
  root.style.setProperty('--color-ios-orange', theme.colors.orange)
  root.style.setProperty('--color-ios-yellow', theme.colors.yellow)
  root.style.setProperty('--color-ios-purple', theme.colors.purple)
  root.style.setProperty('--color-ios-teal', theme.colors.teal)
  root.style.setProperty('--color-ios-pink', theme.colors.pink)
  root.style.setProperty('--color-ios-indigo', theme.colors.indigo)

  root.setAttribute('data-theme', theme.id)
  if (theme.isLight) {
    root.setAttribute('data-theme-light', 'true')
  } else {
    root.removeAttribute('data-theme-light')
  }
}

