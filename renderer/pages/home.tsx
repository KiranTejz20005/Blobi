import React, { useEffect, useMemo, useRef, useState } from 'react'
import Head from 'next/head'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { calmTween } from '../lib/motion'
import { ClipboardList } from 'lucide-react'
import { CheckIcon, FilesIcon, HomeIcon, PencilIcon, SettingsIcon, TasksIcon, WidgetsIcon } from '../components/ui/DockIcons'
import { useAgents, useFinishedAgent, type AgentSession } from '../hooks/useAgents'
import { DOCK_HEIGHT, CardRow, HomeDock } from '../components/widgets/HomeEditor'
import { NotchChassis, CHROME_X, CHROME_Y, PAD } from '../components/notch/NotchChassis'
import { AmbientVideo } from '../components/notch/AmbientVideo'
import { CollapsedStatus, MOMENT_WIDTH, AGENTS_WIDTH, NOTIFICATION_WIDTH, NOTIFICATION_HEIGHT, PLAYING_WIDTH, NO_ACTIVITY, splitLive, type Activity, type Moment } from '../components/notch/CollapsedStatus'
import { barPeekOptions, agentsActive, type BarPeek } from '../lib/barPeek'
import { ClipboardFlyout } from '../components/notch/ClipboardFlyout'
import { MacControlCenterSurface, MacMenuBarStrip } from '../components/notch/MacControlCenter'
import { useClipboardHistory } from '../hooks/useClipboardHistory'
import { SatelliteView } from '../components/notch/Satellite'
import type { ActivityEvent } from '../lib/activity'
import { ViewRail, RailButton, AgentChatRailButton, type ViewDefinition } from '../components/notch/ViewSwitcher'
import { SettingsPanel, BOTS, DEFAULT_SETTINGS, DOCK_SCALE, SETTINGS_PANE, type Settings } from '../components/widgets/SettingsPanel'
import { applyTheme } from '../lib/themes'
import { DeskView, DESK_WIDTH, DESK_HEIGHT } from '../components/widgets/DeskView'
import { AppsRow } from '../components/widgets/AppsRow'
import { useFocusLog } from '../hooks/useFocusLog'
import { FileStrip, SHELF_HEIGHT, shelfWidth } from '../components/widgets/FileStrip'
import { CaptureView, CAPTURE_HEIGHT, CAPTURE_WIDTH } from '../components/widgets/CaptureView'
import { DoneView, DONE_HEIGHT, DONE_WIDTH } from '../components/widgets/DoneView'
import { ReminderView, REMINDER_HEIGHT, REMINDER_WIDTH } from '../components/widgets/ReminderView'
import { AgentAskView, AGENT_ASK_WIDTH, agentAskHeight } from '../components/widgets/AgentAskView'
import { AgentChatView, AGENT_CHAT_WIDTH, AGENT_CHAT_HEIGHT } from '../components/widgets/AgentChatView'
import { FlowCapsule } from '../components/notch/FlowCapsule'
import { useFlowDictation } from '../hooks/useFlowDictation'
import { ClaudeGlyph, ASKING } from '../components/ui/ClaudeGlyph'
import { useReminders, type Reminder } from '../hooks/useReminders'
import type { FileItem } from '../hooks/useFiles'
import { companionColor } from '../components/ui/Companion'
import { CompanionTile, COMPANION_MODES, COMPANION_WIDTH, COMPANION_REMINDER_WIDTH, COMPANION_TIME_WIDTH, type CompanionMode } from '../components/widgets/CompanionTile'
import { MediaTile, TimeTile, TaskTile, MEDIA_WIDTH, MEDIA_LYRICS_WIDTH, TIME_WIDTH, TASK_WIDTH } from '../components/widgets/GlanceTiles'
import { FocusTile, FOCUS_WIDTH } from '../components/widgets/FocusTile'
import { StatusTile, STATUS_WIDTH, statusShown, type StatusPage } from '../components/widgets/StatusTile'
import { AiOrbs, providerWidth, visibleLimits } from '../components/widgets/AiOrbs'
import type { WidgetData } from '../components/widgets/DeviceWidgets'
import { SmartStack, STACK_WIDTH, WidgetsView, widgetsSize } from '../components/widgets/WidgetsView'
import { AloneContext, TILE, TILE_GAP } from '../components/ui/tile'
import { MAX_CARDS } from '../lib/glance'
import { WIDGETS, type WidgetId, availableWidgets, homeCardCount, orderedWidgets, canGoHome, DEFAULT_CITIES, DEFAULT_COINS, isSmallWidget, sizeFor, span, widgetSize, type SizeKey } from '../lib/widgets'
import { Widget } from '../components/widgets/DeviceWidgets'
import { useStopwatch } from '../hooks/useStopwatch'
import { onStoreChange } from '../lib/store'
import { usePhoto } from '../hooks/usePhoto'
import { useNowPlaying } from '../hooks/useNowPlaying'
import { useDominantColor } from '../hooks/useDominantColor'
import { useTimer } from '../hooks/useTimer'
import { useTasks } from '../hooks/useTasks'
import { refreshAiLimits, useAiLimits } from '../hooks/useAiLimits'
import { usePrivacy } from '../hooks/usePrivacy'
import { useHeadphones } from '../hooks/useHeadphones'
import { useBattery } from '../hooks/useBattery'
import { MENU_BAR_WINDOW_CONTROLS_GUTTER, useReserveWindowChrome } from '../hooks/useReserveWindowChrome'
import { useScreenTime } from '../hooks/useScreenTime'

/** The places to go, as circles on the dock. Settings is a control, not a
 *  place, so it sits after them with the lock. */
const VIEWS: ViewDefinition[] = [
  { id: 'glance', label: 'Home', icon: <HomeIcon /> },
  { id: 'widgets', label: 'Widgets', icon: <WidgetsIcon /> },
  { id: 'desk', label: 'Focus & tasks', icon: <TasksIcon /> },
  { id: 'files', label: 'Files', icon: <FilesIcon /> },
]

/** Each view sets the shell it needs; the notch springs between them. */
const SIZES: Record<string, { width: number; height: number }> = {
  desk: { width: DESK_WIDTH, height: DESK_HEIGHT },
  settings: { width: CHROME_X + 620, height: CHROME_Y + SETTINGS_PANE },
  'agent-chat': { width: AGENT_CHAT_WIDTH, height: CHROME_Y + AGENT_CHAT_HEIGHT },
  'agent-diff': { width: 620, height: 440 },
}

/** How far a left- or right-aligned notch sits from the screen's edge; its curved ears need the room. */
const EDGE_MARGIN = 20
/** The notch's side padding around the card row. */
const PADDING = PAD
/** The bar, a clear step, the cards, and room below them. */
const GLANCE_HEIGHT = CHROME_Y + TILE

/** The battery levels that each get a warning on the way down, lowest first. */
const LOW_STEPS = [0.1, 0.2]

/** Calls `announce` with a name newly in `names` since the last change. */
function useArrivals(names: string[], announce: (name: string) => void) {
  const key = names.join(';')
  const last = useRef<string[]>([])
  useEffect(() => {
    const arrived = names.find((name) => !last.current.includes(name))
    if (arrived) announce(arrived)
    last.current = names
  }, [key])
}

const formatTransferBytes = (bytes?: number | null): string => {
  if (!bytes || bytes <= 0) return '0 B'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`
}

/** One card in the Home row; a pair of bars carries both of its keys. */
type Card = { key: string; width: number; node: React.ReactNode; keys?: string[] }

export default function HomePage() {
  const calm = useReducedMotion()
  const [mounted, setMounted] = useState(false)
  useEffect(() => {
    setMounted(true)
  }, [])
  const nowPlaying = useNowPlaying()
  const albumTint = useDominantColor(nowPlaying?.thumbnailUrl)
  const timer = useTimer()
  const tasks = useTasks()
  const reminders = useReminders()
  const focusLog = useFocusLog(timer)
  const stopwatch = useStopwatch()
  const [view, setView] = useState('glance')
  const [activeChatSession, setActiveChatSession] = useState<AgentSession | null>(null)
  const [chatInitialTab, setChatInitialTab] = useState<'chat' | 'diff'>('chat')
  const [editingHome, setEditingHome] = useState(false)
  const { sessions: agentSessions, decide: decideAgent } = useAgents()
  const stageRef = useRef<HTMLDivElement>(null)
  // A file dragged over the notch from outside: open Files, where the shelf is
  // waiting to take it.
  const [dragging, setDragging] = useState(false)
  // The shelf's size follows what is on it: a slim well, widening per file.
  const [shelfCount, setShelfCount] = useState(0)
  useEffect(() => {
    let depth = 0
    const hasFiles = (event: DragEvent) => Array.from(event.dataTransfer?.types ?? []).includes('Files')
    const enter = (event: DragEvent) => {
      if (!hasFiles(event)) return
      depth += 1
      setDragging(true)
      setView('files')
    }
    const leave = (event: DragEvent) => {
      if (!hasFiles(event)) return
      depth = Math.max(0, depth - 1)
      if (depth === 0) setDragging(false)
    }
    const end = () => {
      depth = 0
      setDragging(false)
    }
    // A drop anywhere on the notch lands on the shelf, not only on its well
    // (which handles its own drops and marks them handled). If the shelf is
    // not on screen yet (the notch was still opening), the paths are saved
    // straight to its list and it shows them when it appears.
    const drop = (event: DragEvent) => {
      end()
      if (event.defaultPrevented || !hasFiles(event)) return
      event.preventDefault()
      const paths = Array.from(event.dataTransfer?.files ?? [])
        .map((file) => window.bridge?.pathOf(file) ?? '')
        .filter(Boolean)
      if (!paths.length) return
      setView('files')
      const taken = !window.dispatchEvent(new CustomEvent('shelf:add', { detail: paths, cancelable: true }))
      if (!taken)
        void window.bridge
          ?.invoke<string[]>('store:get', 'shelf')
          .then((list) => window.bridge?.invoke('store:set', 'shelf', [...(list ?? []).filter((p) => !paths.includes(p)), ...paths]))
    }
    // Anything dropped outside a drop target must not navigate the window.
    const over = (event: DragEvent) => hasFiles(event) && event.preventDefault()
    window.addEventListener('dragenter', enter)
    window.addEventListener('dragleave', leave)
    window.addEventListener('dragover', over)
    window.addEventListener('drop', drop)
    window.addEventListener('dragend', end)
    return () => {
      window.removeEventListener('dragenter', enter)
      window.removeEventListener('dragleave', leave)
      window.removeEventListener('dragover', over)
      window.removeEventListener('drop', drop)
      window.removeEventListener('dragend', end)
    }
  }, [])
  const [hubOpen, setHubOpen] = useState(false)
  /** The player shows the song's lyrics beside it; off whenever the notch folds, so nothing is looked up unasked. */
  const [lyricsOpen, setLyricsOpen] = useState(false)
  /** Which face the Right now card shows; on Usage it stays even with nothing happening. */
  const [statusPage, setStatusPage] = useState<StatusPage>('now')

  // Moments: something happens while the notch is closed (a screenshot, a
  // focus session ending), so it opens on it by itself for a few seconds,
  // then folds away (hovering keeps it) and the view before it comes back.
  const [capture, setCapture] = useState<FileItem | null>(null)
  const [holdOpen, setHoldOpen] = useState(false)
  const [closeKey, setCloseKey] = useState(0)
  const notchOpen = useRef(false)
  const catchScreenshots = useRef(true)
  /** The view to return to once a moment folds away; null when not peeking. */
  const beforePeek = useRef<string | null>(null)
  const release = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const peek = (target: string, ms: number) => {
    setView((current) => {
      if (beforePeek.current === null) beforePeek.current = current
      return target
    })
    setHoldOpen(true)
    clearTimeout(release.current)
    release.current = setTimeout(() => setHoldOpen(false), ms)
  }
  useEffect(() => () => clearTimeout(release.current), [])

  useEffect(
    () =>
      window.bridge?.on<string>('screenshot:new', async (file) => {
        // Switched off, or open and in use: do not pull the notch out from under the user.
        if (!catchScreenshots.current || notchOpen.current) return
        const [item] = (await window.bridge?.invoke<FileItem[]>('files:describe', [file])) ?? []
        if (!item) return
        setCapture(item)
        peek('capture', 4500)
      }),
    [],
  )
  const openChanged = (open: boolean) => {
    notchOpen.current = open
    setNotchExpanded(open)
    // Folded away: the moment is over; the notch is itself again next time.
    if (!open) {
      setLyricsOpen(false)
      if (beforePeek.current !== null) setView(beforePeek.current)
      beforePeek.current = null
      setCapture(null)
    }
  }

  const { photo } = usePhoto()
  const privacy = usePrivacy()
  const headphones = useHeadphones()

  // "Just connected" moments on the closed bar: headphones, a Wi-Fi network,
  // a Bluetooth device. Each shows for a beat. What is already connected when
  // the app starts is not news, so changes count only after a short warm-up.
  const [moment, setMoment] = useState<Moment | null>(null)
  const momentTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const lastHeadphones = useRef(0)
  const warm = useRef(false)
  useEffect(() => {
    const t = setTimeout(() => (warm.current = true), 12000)
    return () => {
      clearTimeout(t)
      clearTimeout(momentTimer.current)
    }
  }, [])
  const show = (next: Moment, ms = 1600) => {
    setMoment(next)
    clearTimeout(momentTimer.current)
    momentTimer.current = setTimeout(() => setMoment(null), ms)
  }

  // Things that last: a recording, a build, a download. They own the bar until they end.
  const [activity, setActivity] = useState<Activity>(NO_ACTIVITY)
  useEffect(
    () =>
      window.bridge?.on<ActivityEvent>('activity:event', (event) => {
        const quiet = notchOpen.current || !warm.current
        switch (event.kind) {
          case 'brightness':
            if (!quiet) show({ kind: 'brightness', name: 'Brightness', level: event.level })
            break
          case 'recording':
            setActivity((a) => ({ ...a, recording: event.app ? { app: event.app, since: a.recording?.since ?? Date.now() } : null }))
            break
          case 'build':
            setActivity((a) => ({ ...a, build: event.name ? { name: event.name, since: a.build?.since ?? Date.now() } : null }))
            break
          case 'notification':
            if (!quiet && (event.title || event.body)) show({ kind: 'notification', name: event.title || event.app, app: event.app, body: event.body }, 4500)
            break
          case 'download':
            if (event.state === 'active') setActivity((a) => ({ ...a, download: { name: event.name, bytes: event.bytes } }))
            else {
              setActivity((a) => ({ ...a, download: null }))
              if (!quiet) show({ kind: 'download-done', name: event.name })
            }
            break
        }
      }),
    [],
  )
  useEffect(() => {
    if (!headphones) return
    lastHeadphones.current = Date.now()
    // The charge, when Windows reports it for a device of that name.
    const charge = privacy.bluetooth.find((device) => device.name === headphones)?.battery
    show({ kind: 'headphones', name: headphones, level: charge == null ? null : charge / 100 })
  }, [headphones])
  const wifiName = privacy.wifi?.name ?? null
  const lastWifi = useRef<string | null>(null)
  useEffect(() => {
    if (warm.current && wifiName && wifiName !== lastWifi.current) show({ kind: 'wifi', name: wifiName })
    lastWifi.current = wifiName
  }, [wifiName])
  useArrivals(
    privacy.bluetooth.map((device) => device.name),
    (name) => {
      const charge = privacy.bluetooth.find((device) => device.name === name)?.battery
      // Headphones already had their moment a moment ago: one is enough,
      // unless this one brings the charge, which that one could not know.
      const said = Date.now() - lastHeadphones.current < 30000
      if (!warm.current || (said && charge == null)) return
      show({ kind: 'bluetooth', name, level: charge == null ? null : charge / 100 })
    },
  )

  // An app taking the microphone or camera: its name, in the dot's colour.
  // Whatever was already in use when the app started is not news either.
  useArrivals(privacy.micApps, (name) => warm.current && show({ kind: 'mic', name, detail: 'Microphone' }))
  useArrivals(privacy.cameraApps, (name) => warm.current && show({ kind: 'camera', name, detail: 'Camera' }))

  // The battery: unplugging and plugging in each get a moment with the charge,
  // and running low gets one at each step down. A desktop never changes state,
  // so it never says anything; the state at start is not news.
  const battery = useBattery()
  const lastCharging = useRef<boolean | null>(null)
  useEffect(() => {
    if (!battery.supported) return
    if (lastCharging.current !== null && battery.charging !== lastCharging.current)
      show(battery.charging ? { kind: 'charging', name: 'Charging', level: battery.level } : { kind: 'battery', name: 'On Battery', level: battery.level })
    lastCharging.current = battery.charging
  }, [battery.supported, battery.charging])
  /** The lowest step already warned about; charging starts over. */
  const warnedAt = useRef(1)
  useEffect(() => {
    if (!battery.supported) return
    if (battery.charging) {
      warnedAt.current = 1
      return
    }
    const step = LOW_STEPS.find((level) => battery.level <= level && warnedAt.current > level)
    if (step === undefined) return
    warnedAt.current = step
    show({ kind: 'battery', name: 'Low Battery', level: battery.level })
  }, [battery.supported, battery.charging, battery.level])

  // Fully charged: the charge reaching 100 while plugged in gets its own moment, once per plug-in.
  const toldFull = useRef(false)
  useEffect(() => {
    if (!battery.supported) return
    if (!battery.charging) toldFull.current = false
    else if (battery.level >= 0.995 && !toldFull.current && warm.current) {
      toldFull.current = true
      show({ kind: 'full', name: 'Full Battery', level: 1 })
    }
  }, [battery.supported, battery.charging, battery.level])

  // A focus session starting or ending says so on the closed bar, the way a Focus turning on does.
  const wasRunning = useRef(false)
  useEffect(() => {
    if (!notchOpen.current && warm.current) {
      if (timer.isRunning && !wasRunning.current) {
        show({ kind: 'focus', name: 'Focus', detail: 'On' })
      } else if (!timer.isRunning && wasRunning.current) {
        // Paused timer has remainingMs > 0 and is not finished.
        // Do NOT show the "Focus Off" banner when paused!
        if (timer.remainingMs === 0 || timer.finished) {
          show({ kind: 'focus-off', name: 'Focus' })
        }
      }
    }
    wasRunning.current = timer.isRunning
  }, [timer.isRunning, timer.remainingMs, timer.finished])

  // The speakers: the closed bar answers a volume key or a mute with the level, as the Island does.
  // Read while closed only; the helper behind it is one persistent process, so a poll is a line, not a launch.
  useEffect(() => {
    let last: { level: number; muted: boolean } | null = null
    const poll = async () => {
      if (notchOpen.current) return
      const now = await window.bridge?.invoke<{ level: number; muted: boolean } | null>('volume:get')
      if (!now) return
      const changed = last && (Math.abs(now.level - last.level) > 0.004 || now.muted !== last.muted)
      last = now
      if (changed && warm.current) show({ kind: 'volume', name: 'Volume', level: now.level, detail: now.muted ? 'muted' : undefined })
    }
    void poll()
    const id = setInterval(poll, 1200)
    return () => clearInterval(id)
  }, [])

  // An update that has downloaded and is waiting for a restart.
  useEffect(
    () =>
      window.bridge?.on<{ status: string; next?: string }>('update:state', (state) => {
        if (state.status === 'ready' && !notchOpen.current) show({ kind: 'update', name: 'Update', detail: state.next ? `v${state.next}` : 'Ready' })
      }),
    [],
  )

  // AirDrop: When a file is received from or sent to a connected mobile device
  useEffect(() => {
    return window.bridge?.on<{
      id?: string
      name?: string
      size?: number
      filePath?: string
      sender?: string
    }>('phone:file-received', (item) => {
      if (!item || !item.name) return
      const isSent = item.sender === 'laptop'
      show(
        {
          kind: 'file-received',
          name: item.name,
          detail: formatTransferBytes(item.size),
          body: item.filePath,
          app: isSent ? 'sent' : 'received',
        },
        5500,
      )
    })
  }, [])

  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS)
  const settingsLoaded = useRef(false)
  // With nothing chosen, the AI readings stand in rather than an empty notch —
  // so they are fetched then too. Otherwise nothing is asked of Anthropic or
  // OpenAI while the readings are switched off.
  // Settings also needs them, to count the cards a switch would add.
  const nothingChosen = !settings.showAvatar && !settings.showMusic && !settings.showTasks && !settings.showFocus
  const collapsedWantsAi = settings.collapsedRight === 'ai'
  const aiLimits = useAiLimits(settings.showAiUsage || nothingChosen || view === 'settings' || collapsedWantsAi)
  const flow = useFlowDictation()
  // Switching AI usage back on after declining is what asks again (ipc/limits.ts).
  useEffect(() => {
    if (settings.showAiUsage || collapsedWantsAi) void refreshAiLimits()
  }, [settings.showAiUsage, collapsedWantsAi])

  useEffect(() => {
    window.bridge
      ?.invoke<Partial<Settings>>('store:get', 'settings')
      .then(async (stored) => {
        const loadedSettings: Settings = {
          ...DEFAULT_SETTINGS,
          ...stored,
          // Translucent became Glass, now a real blur; Mica is gone, so it is Default.
          notchStyle:
            (stored?.notchStyle as string) === 'translucent'
              ? 'glass'
              : (stored?.notchStyle as string) === 'mica'
                ? 'black'
                : (stored?.notchStyle ?? DEFAULT_SETTINGS.notchStyle),
          // Focus lives in the companion now; the glance card is retired.
          showFocus: false,
          // Older settings kept a list of topics under another name; the first
          // one becomes the mode.
          // The AI mode became Screen time, and Tasks became Reminder.
          // Anything that is not a mode (nothing stored yet, or a bad value) is the default.
          companionMode: ((mode) => (COMPANION_MODES.some((m) => m.id === mode) ? (mode as CompanionMode) : DEFAULT_SETTINGS.companionMode))(
            (stored?.companionMode as string) === 'ai'
              ? 'screen'
              : (stored?.companionMode as string) === 'tasks'
                ? 'reminder'
                : (stored?.companionMode ?? (Array.isArray((stored as any)?.companionSays) ? (stored as any).companionSays[0] : undefined)),
          ),
        }

        try {
          const actualStartOnBoot = await window.bridge?.invoke<boolean>(
            'settings:start-on-boot',
            stored?.startOnBoot ?? DEFAULT_SETTINGS.startOnBoot,
          )
          if (typeof actualStartOnBoot === 'boolean') {
            loadedSettings.startOnBoot = actualStartOnBoot
          }
        } catch {}

        // A companion that has since been retired falls back to Mochi.
        setSettings({ ...loadedSettings, avatar: loadedSettings.avatar === 'photo' || BOTS.includes(loadedSettings.avatar as never) ? loadedSettings.avatar : 'mochi' })
      })
      .catch(() => setSettings(DEFAULT_SETTINGS))
      .finally(() => {
        settingsLoaded.current = true
      })
  }, [])

  useEffect(() => onStoreChange<Settings>('settings', setSettings), [])

  useEffect(() => {
    applyTheme(settings.theme)
  }, [settings.theme])

  // Screen time comes from DeskTime; without it installed the option stays off.
  const screenTime = useScreenTime(
    settings.collapsedRight === 'screen' || (settings.showAvatar && settings.companionMode === 'screen') || true,
  )
  const collapsedRight = settings.collapsedRight === 'screen' && !screenTime.installed ? 'time' : (settings.collapsedRight ?? 'time')
  const companionMode = settings.companionMode === 'screen' && !screenTime.installed ? 'focus' : settings.companionMode

  // A browser in front: the main process says when to tuck out of its tabs' way.
  const [tucked, setTucked] = useState(false)
  useEffect(() => {
    void window.bridge?.invoke<boolean>('notch:tucked').then((t) => setTucked(Boolean(t)))
    return window.bridge?.on<boolean>('notch:tucked', setTucked)
  }, [])

  useEffect(() => {
    if (!settingsLoaded.current) return
    void window.bridge?.invoke('store:set', 'settings', settings)
    void window.bridge?.invoke('settings:start-on-boot', settings.startOnBoot)
  }, [settings])

  catchScreenshots.current = settings.catchScreenshots ?? true

  // Tabs taken off the dock. On a hidden one, move to the first still shown;
  // with none shown, the notch simply opens on the glance.
  const shownViews = VIEWS.filter((v) => !(settings.hiddenViews ?? []).includes(v.id))
  useEffect(() => {
    if (VIEWS.some((v) => v.id === view) && !shownViews.some((v) => v.id === view)) setView(shownViews[0]?.id ?? 'glance')
  }, [settings.hiddenViews, view])

  // The apps bar's place: on the right when the tabs dock is under the notch
  // (so the two do not stack), otherwise under the notch; or wherever chosen.
  // They never share a side: a chosen side the dock already has (older settings) falls back to auto.
  // Against a screen edge (notch left or right) that side has no room, so the
  // dock and apps bar never take it.
  const align = settings.notchAlign ?? 'center'
  const free = (['bottom', 'right', 'left'] as const).filter((side) => side !== align)
  const chosenDock = settings.dockSide ?? 'bottom'
  const dockSideNow = free.includes(chosenDock) ? chosenDock : 'bottom'
  const chosenApps = settings.appsSide ?? 'auto'
  const wantedApps = chosenApps === 'auto' ? (dockSideNow === 'bottom' ? 'right' : 'bottom') : chosenApps
  const appsSide = wantedApps !== dockSideNow && free.includes(wantedApps) ? wantedApps : free.find((side) => side !== dockSideNow)!

  const reserveWindowChrome = useReserveWindowChrome()
  const isPlayingAudio = Boolean(nowPlaying?.isPlaying)
  const [clipboardOpen, setClipboardOpen] = useState(false)
  const [controlOpen, setControlOpen] = useState(false)
  const [peekIndex, setPeekIndex] = useState(0)
  const [notchExpanded, setNotchExpanded] = useState(false)
  const clipboardAnchorRef = useRef<HTMLButtonElement>(null)
  const controlCenterTriggerRef = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (!notchExpanded) setClipboardOpen(false)
  }, [notchExpanded])

  useEffect(() => {
    if (settings.showMenuBarStrip === false) setControlOpen(false)
  }, [settings.showMenuBarStrip])

  // Flyouts use `data-notch-part`; main hit-testing only polls while the notch is open unless we nudge it.
  useEffect(() => {
    if (!controlOpen && !clipboardOpen) return
    const report = () => window.dispatchEvent(new Event('notch:report-bounds'))
    report()
    const tick = window.setInterval(report, 250)
    return () => window.clearInterval(tick)
  }, [controlOpen, clipboardOpen])
  const { items: clipItems, copy: copyClip, pin: pinClip, remove: removeClip, clear: clearClip } = useClipboardHistory()

  useEffect(
    () =>
      window.bridge?.on('notch:control-center-toggle', () => {
        setControlOpen((open) => !open)
        setClipboardOpen(false)
      }),
    [],
  )
  // The style only changes the background: the glow follows the album (when
  // that setting is on) and the readings stay white, whatever the material.
  const orbTint = '255, 255, 255'

  const shownLimits = settings.showAiUsage || nothingChosen ? visibleLimits(aiLimits, settings.hiddenLimits) : []
  // What the companion may speak about: the chosen windows, whether or not their cards are on.
  const companionLimits = visibleLimits(aiLimits, settings.hiddenLimits)
  /** The companion's colour, which the desk borrows so both views agree. */
  const accent = settings.avatar === 'photo' ? '#ffffff' : companionColor(settings.avatar)
  const showCompanion = settings.showAvatar && (settings.avatar !== 'photo' || Boolean(photo))

  // A focus session just ended: the notch opens on the Done card alone for a
  // few seconds, wherever the timer was started. Already open on a view that
  // shows the timer (the glance's focus companion, the desk), it says Done there.
  // A reminder comes due: the notch opens on it, whatever it was showing,
  // and holds for a minute (hovering keeps it longer). Each reminder rings
  // once per time it is set for, so a snoozed one rings again.
  /** True while the notch is open because an agent asked, so answering it folds the notch away again. */
  const beforeAsk = useRef(false)
  const [ringing, setRinging] = useState<Reminder | null>(null)
  const rung = useRef(new Set<string>())
  useEffect(() => {
    const due = reminders.due
    if (!due || rung.current.has(`${due.id}@${due.at}`)) return
    rung.current.add(`${due.id}@${due.at}`)
    setRinging(due)
    peek('reminder', 60_000)
  }, [reminders.due?.id, reminders.due?.at])
  const endRing = () => {
    setHoldOpen(false)
    setCloseKey((k) => k + 1)
  }

  const wasFinished = useRef(timer.finished)
  useEffect(() => {
    const showsTimer = view === 'desk' || (view === 'glance' && showCompanion && companionMode === 'focus')
    if (timer.finished && !wasFinished.current && !(notchOpen.current && showsTimer)) peek('done', 6000)
    wasFinished.current = timer.finished
  }, [timer.finished])
  const media = settings.showMusic && nowPlaying?.title ? nowPlaying : null
  // Focus takes the task into its own card, so the task card only stands
  // alone without it. The time card is the last resort: only when there is
  // nothing else at all, not even an AI reading.
  // The card is on by default, so on a first launch it must not push the AI
  // readings off a full glance: it yields when the cards would pass MAX_CARDS.
  const widgetIds = availableWidgets(orderedWidgets(settings.widgetOrder), { screenTime: screenTime.installed, agents: settings.showAgents === true })
  const widgetData: WidgetData = {
    battery,
    bluetooth: privacy.bluetooth,
    wifi: privacy.wifi,
    reminders,
    tasks,
    timer,
    minutes: settings.focusMinutes ?? 25,
    stopwatch,
    media: nowPlaying?.title ? nowPlaying : null,
    tint: albumTint,
    countdown: settings.countdownDate ? { label: settings.countdownLabel ?? '', date: settings.countdownDate } : undefined,
    screenMs: screenTime.ms,
    cities: settings.worldClocks ?? DEFAULT_CITIES,
    place: settings.weatherPlace,
    unit: settings.tempUnit ?? 'c',
    icsUrl: settings.icsUrl || undefined,
    cryptoCoins: settings.cryptoCoins ?? DEFAULT_COINS,
    cryptoCurrency: settings.cryptoCurrency ?? 'usd',
    newsFeed: settings.newsFeed || undefined,
    focus: focusLog,
    waterGoal: settings.waterGoal ?? 8,
  }
  // The stack only holds small widgets; with none switched on there is nothing to stack.
  const showStack = (settings.showStack ?? false) && widgetIds.some((id) => isSmallWidget(id, settings.widgetSizes))
  // The widgets picked for Home, as cards of their own: what fits after the cards before them.
  const baseCards = (showCompanion ? 1 : 0) + (media ? 1 : 0) + (settings.showFocus ? 1 : 0) + (showStack ? 1 : 0) + (settings.showStatus && (statusShown(privacy, battery) || statusPage === 'usage') ? 1 : 0)
  const homeShown = availableWidgets(settings.homeWidgets ?? [], { screenTime: screenTime.installed, agents: settings.showAgents === true })
    .filter(canGoHome)
    .filter((_, i, all) => homeCardCount(all.slice(0, i + 1)) <= Math.max(0, MAX_CARDS - baseCards))
  const otherCards = homeShown.length + (showCompanion ? 1 : 0) + (media ? 1 : 0) + (settings.showFocus ? 1 : 0) + (showStack ? 1 : 0) + (settings.showStatus && (statusShown(privacy, battery) || statusPage === 'usage') ? 1 : 0)
  const showTaskCard = settings.showTasks && !settings.showFocus && otherCards + shownLimits.length < MAX_CARDS
  const showTime = !showCompanion && !media && !showTaskCard && !settings.showFocus && !showStack && homeShown.length === 0 && shownLimits.length === 0
  const editing = editingHome && view === 'glance'
  // Sessions show nowhere unless the user turned them on in Settings.
  const shownAgents = settings.showAgents === true ? agentSessions : []
  const finishedAgent = useFinishedAgent(shownAgents)
  const agentCircle = agentsActive(shownAgents) || finishedAgent !== null
  /** The notch splits: it keeps one thing, and a second running thing gets a circle beside it. */
  const live = splitLive({ nowPlaying, timer, agents: shownAgents, activity })
  const peekChoices = useMemo(
    () => barPeekOptions({ nowPlaying, timer, activity, agents: shownAgents }),
    [nowPlaying, timer, activity, shownAgents],
  )
  const peekKey = peekChoices.join(',')
  useEffect(() => setPeekIndex(0), [peekKey])
  const barPeek: BarPeek | null = peekChoices.length > 1 ? peekChoices[peekIndex % peekChoices.length]! : null
  // Circles beside the notch: the second running thing, and the agents. Each sits on the side with
  // room: with the notch in the middle, the agents go left and the rest right; at an edge, both go inward.
  const roomSide: 'left' | 'right' = (settings.notchAlign ?? 'center') === 'right' ? 'left' : 'right'
  const agentSide: 'left' | 'right' = (settings.notchAlign ?? 'center') === 'center' ? 'left' : roomSide
  // An agent needs an answer (a permission, or a question): the notch opens on it, whatever it was
  // showing, and stays until it is answered or put off. If the notch is already open and in use,
  // it is left alone: the circle asks instead. Each request pops once; Later and the circle's
  // Answer button are the ways back to one.
  const asking = shownAgents.find((a) => a.pending) ?? null
  // Answering clears the request at once, but the notch is still on its view for a beat
  // ("Sent to Claude", then it folds): the view keeps the last request until it has gone.
  const lastAsking = useRef(asking)
  if (asking) lastAsking.current = asking
  const askShown = asking ?? lastAsking.current
  const askedKey = asking?.pending?.id ?? null
  const askedBefore = useRef(new Set<string>())
  useEffect(() => {
    if (!askedKey) {
      // Answered (here, or in the terminal): fold away if that is what was open, once
      // "Sent to Claude" has been read. A new request in the meantime cancels the fold.
      if (!beforeAsk.current) return
      const fold = setTimeout(() => {
        beforeAsk.current = false
        setHoldOpen(false)
        setCloseKey((k) => k + 1)
      }, 900)
      return () => clearTimeout(fold)
    }
    if (askedBefore.current.has(askedKey) || notchOpen.current) return undefined
    askedBefore.current.add(askedKey)
    beforeAsk.current = true
    peek('agent', 10 * 60_000)
    return undefined
  }, [askedKey])
  const laterAsk = () => {
    beforeAsk.current = false
    setHoldOpen(false)
    setCloseKey((k) => k + 1)
  }
  const askAgain = () => {
    beforeAsk.current = true
    peek('agent', 10 * 60_000)
  }
  const circles = [
    live.side && (
      <SatelliteView
        key={`live:${live.side}`}
        kind={live.side}
        side={roomSide}
        timer={timer}
        minutes={settings.focusMinutes ?? 25}
        activity={activity}
        avatar={showCompanion ? settings.avatar : null}
      />
    ),
    agentCircle && (
      <SatelliteView
        key="agents"
        kind="agents"
        side={agentSide}
        timer={timer}
        minutes={settings.focusMinutes ?? 25}
        agents={shownAgents}
        justFinished={finishedAgent}
        onDecide={decideAgent}
        onAsk={askAgain}
        onOpenChat={(session) => {
          setActiveChatSession(session)
          setChatInitialTab('chat')
          setView('agent-chat')
        }}
        onOpenDiff={(session) => {
          setActiveChatSession(session)
          setChatInitialTab('diff')
          setView('agent-chat')
        }}
      />
    ),
  ]
  const circlesOn = (side: 'left' | 'right') => {
    const on = [live.side && roomSide === side && circles[0], agentCircle && agentSide === side && circles[1]].filter(Boolean)
    return on.length ? on : null
  }
  const wouldFit = (id: WidgetId) => baseCards + homeCardCount([...homeShown, id]) <= MAX_CARDS
  const homeOptions = WIDGETS.map((w) => w.id as WidgetId).filter((id) => !(settings.homeWidgets ?? []).includes(id) && (id !== 'screen' || screenTime.installed))
  const setHome = (ids: WidgetId[]) => setSettings((s) => ({ ...s, homeWidgets: ids }))
  /** Save the cards' order; keys that are not on screen right now keep their place after these. */
  const reorderCards = (keys: string[]) => setSettings((s) => ({ ...s, cardOrder: [...keys, ...(s.cardOrder ?? []).filter((k) => !keys.includes(k))] }))
  /** Put a widget on Home at this position among the cards. */
  const addHome = (id: WidgetId, at: number) => {
    const keys = orderedKeys.slice()
    keys.splice(Math.min(at, keys.length), 0, id)
    setSettings((s) => ({ ...s, homeWidgets: [...(s.homeWidgets ?? []), id], cardOrder: keys }))
  }
  const renderHome = (id: WidgetId) => {
    const dims = widgetSize(id, settings.widgetSizes)
    const size = sizeFor(id, settings.widgetSizes)
    return dims.h === 1 ? (
      <div className="flex shrink-0 items-center" style={{ width: span(dims.w), height: TILE }}>
        <div className="w-full">
          <Widget id={id} data={widgetData} size={size} />
        </div>
      </div>
    ) : (
      <Widget id={id} data={widgetData} size={size} />
    )
  }
  const showStatus = settings.showStatus && (statusShown(privacy, battery) || statusPage === 'usage')

  // Every card, in order, with its width — the notch is exactly as wide as
  // they need. Past MAX_CARDS the AI cards, which come last, are the ones left off.
  const companionWidth =
    // Wide while reminders show their list, or the clock its day. Focus's lengths take the card's face and keep its width.
    hubOpen && companionMode === 'reminder'
        ? COMPANION_REMINDER_WIDTH
        : hubOpen && companionMode === 'time'
          ? COMPANION_TIME_WIDTH
          : COMPANION_WIDTH
  // Every card in the row, keyed, in the default order; the user's own order is laid over it.
  const cardList: Card[] = ([
    showCompanion && {
      key: 'companion',
      width: companionWidth,
      node: (
        <CompanionTile
          avatar={settings.avatar}
          photo={photo}
          tasks={tasks}
          reminders={reminders}
          timer={timer}
          screenMs={screenTime.ms}
          track={nowPlaying?.title ?? null}
          playing={isPlayingAudio}
          mode={companionMode}
          sleeps={settings.companionSleeps ?? 'time'}
          minutes={settings.focusMinutes ?? 25}
          onMinutes={(m) => setSettings((s) => ({ ...s, focusMinutes: m }))}
          open={hubOpen}
          onToggle={() => setHubOpen((o) => !o)}
        />
      ),
    },
    media && { key: 'media', width: lyricsOpen ? MEDIA_LYRICS_WIDTH : MEDIA_WIDTH, node: <MediaTile media={media} tint={albumTint} lyrics={lyricsOpen} onLyrics={setLyricsOpen} /> },
    showTime && { key: 'time', width: TIME_WIDTH, node: <TimeTile /> },
    showTaskCard && { key: 'tasks', width: TASK_WIDTH, node: <TaskTile tasks={tasks} accent={accent} /> },
    settings.showFocus && {
      key: 'focus',
      width: FOCUS_WIDTH,
      node: <FocusTile timer={timer} tasks={settings.showTasks ? tasks : undefined} minutes={settings.focusMinutes ?? 25} />,
    },
    showStack && { key: 'stack', width: STACK_WIDTH, node: <SmartStack ids={widgetIds} data={widgetData} sizes={settings.widgetSizes} /> },
    ...homeShown.map((id) => ({ key: id as string, width: span(widgetSize(id, settings.widgetSizes).w), node: renderHome(id) })),
    // The bar's edge readings, while the notch is open: only when there are any.
    showStatus && { key: 'status', width: STATUS_WIDTH, node: <StatusTile privacy={privacy} battery={battery} page={statusPage} onPage={setStatusPage} /> },
  ] as (Card | false | null | undefined)[]).filter((card): card is Card => !!card)
  const saved = settings.cardOrder ?? []
  // Two bars of one width share a card: a bar is half a card tall, so a pair fills it.
  // While editing they stay separate cards, so each can be dragged on its own.
  const isBar = (key: string) => WIDGETS.some((w) => w.id === key && widgetSize(w.id as WidgetId, settings.widgetSizes).h === 1)
  const layout = (list: Card[]) => {
    const cards = [...list].sort((x, y) => {
      const i = saved.indexOf(x.key)
      const j = saved.indexOf(y.key)
      return (i < 0 ? Infinity : i) - (j < 0 ? Infinity : j) || list.indexOf(x) - list.indexOf(y)
    })
    const shown: Card[] = []
    for (let i = 0; i < cards.length; i++) {
      const c = cards[i]
      const d = cards[i + 1]
      if (!editing && d && isBar(c.key) && isBar(d.key) && c.width === d.width) {
        shown.push({
          key: c.key,
          keys: [c.key, d.key],
          width: c.width,
          node: (
            <div className="flex shrink-0 flex-col" style={{ width: c.width, height: TILE, gap: 10 }}>
              <Widget id={c.key as WidgetId} data={widgetData} size={sizeFor(c.key as WidgetId, settings.widgetSizes)} />
              <Widget id={d.key as WidgetId} data={widgetData} size={sizeFor(d.key as WidgetId, settings.widgetSizes)} />
            </div>
          ),
        })
        i++
      } else shown.push(c)
    }
    return { cards, shown }
  }
  // The AI cards come last by default, and only as many as fit after the rest.
  const aiShown = shownLimits.slice(0, Math.max(0, MAX_CARDS - layout(cardList).shown.length))
  const aiCards: Card[] = aiShown.map((provider) => ({ key: `ai:${provider.name}`, width: providerWidth(provider), node: <AiOrbs providers={[provider]} tint={orbTint} /> }))
  const { cards, shown: shownCards } = layout([...cardList, ...aiCards])
  const orderedKeys = cards.map((card) => card.key)
  const fixed = shownCards.map((card) => card.width)
  const widths = fixed
  const glanceWidth = PADDING * 2 + widths.reduce((sum, w) => sum + w, 0) + (widths.length - 1) * TILE_GAP

  const size =
    view === 'glance'
      ? { width: Math.max(320, glanceWidth, editing ? 460 : 0), height: GLANCE_HEIGHT + (editing ? DOCK_HEIGHT : 0) }
      : view === 'widgets'
        ? widgetsSize(widgetIds, settings.widgetSizes)
      : view === 'files'
        ? { width: shelfWidth(shelfCount), height: CHROME_Y + SHELF_HEIGHT }
        : view === 'desk'
          ? { width: DESK_WIDTH, height: DESK_HEIGHT }
        : view === 'agent-chat' || view === 'agent-diff'
          ? { width: AGENT_CHAT_WIDTH, height: CHROME_Y + AGENT_CHAT_HEIGHT }
        : view === 'capture'
          ? { width: CAPTURE_WIDTH, height: CHROME_Y + CAPTURE_HEIGHT }
          : view === 'done'
            ? { width: DONE_WIDTH, height: CHROME_Y + DONE_HEIGHT }
          : view === 'reminder'
            ? { width: REMINDER_WIDTH, height: CHROME_Y + REMINDER_HEIGHT }
          : view === 'agent' && askShown
            ? { width: AGENT_ASK_WIDTH, height: CHROME_Y + agentAskHeight(askShown) }
          : (SIZES[view] ?? { width: Math.max(320, glanceWidth), height: GLANCE_HEIGHT })

  if (!mounted) {
    return (
      <React.Fragment>
        <Head>
          <title>Blobi</title>
        </Head>
      </React.Fragment>
    )
  }

  return (
    <React.Fragment>
      <Head>
        <title>Blobi</title>
      </Head>
      <div
        className={`relative w-full h-full flex items-start pointer-events-none ${align === 'left' ? 'justify-start' : align === 'right' ? 'justify-end' : 'justify-center'}`}
        style={{ padding: align === 'center' ? 0 : `0 ${EDGE_MARGIN}px` }}
      >
        {(settings.showMenuBarStrip !== false) && (
          <div
            className="pointer-events-none absolute top-1 z-[300] transition-[right] duration-200 ease-[cubic-bezier(0.23,1,0.32,1)]"
            style={{ right: reserveWindowChrome && (settings.menuBarAvoidControls !== false) ? MENU_BAR_WINDOW_CONTROLS_GUTTER : 8 }}
          >
            <div className="pointer-events-auto">
              <MacMenuBarStrip
                open={controlOpen}
                triggerRef={controlCenterTriggerRef}
                battery={battery}
                privacy={privacy}
                compact={reserveWindowChrome && (settings.menuBarAvoidControls !== false)}
                onToggleControlCenter={() => {
                  setControlOpen((open) => !open)
                  setClipboardOpen(false)
                }}
                onFocus={() => void window.bridge?.invoke('system:control', 'focus')}
              />
            </div>
          </div>
        )}
        <MacControlCenterSurface
          open={controlOpen}
          onClose={() => setControlOpen(false)}
          onOpenSettings={() => setView('settings')}
          privacy={privacy}
          battery={battery}
          nowPlaying={nowPlaying}
          triggerRef={controlCenterTriggerRef}
        />
        <ClipboardFlyout
          open={clipboardOpen}
          onClose={() => setClipboardOpen(false)}
          items={clipItems}
          onCopy={copyClip}
          onPin={pinClip}
          onRemove={removeClip}
          onClear={clearClip}
          anchorRef={clipboardAnchorRef}
          dockSide={dockSideNow}
        />
        <div className="pointer-events-auto">
          <NotchChassis
            notchStyle={settings.notchStyle}
            ambient={(isOpen) => (
              // Only behind the glance, and only when the music it belongs to is shown.
              <AmbientVideo
                active={settings.ambientVideo && settings.showMusic && isOpen && isPlayingAudio && view === 'glance'}
               accent={accent} />
            )}
            expandedWidth={size.width}
            expandedHeight={size.height}
            dockSide={dockSideNow}
            keepOpen={holdOpen || view === 'agent-chat' || view === 'agent-diff'}
            closedWidth={
              flow.active
                ? 380
                : moment?.kind === 'file-received'
                  ? 370
                  : moment?.kind === 'notification'
                    ? NOTIFICATION_WIDTH
                    : moment
                      ? MOMENT_WIDTH
                      : live.main
                        ? AGENTS_WIDTH
                        : isPlayingAudio
                          ? PLAYING_WIDTH
                          : 240
            }
            satellitesLeft={circlesOn('left')}
            satellitesRight={circlesOn('right')}
            closedHeight={moment?.kind === 'notification' ? NOTIFICATION_HEIGHT : moment?.kind === 'file-received' ? 52 : undefined}
            belowSide={appsSide}
            below={
              (settings.deskApps ?? 'most') !== 'off' && (settings.appsOn ?? ['files']).includes(view) ? (
                <AppsRow
                  side={appsSide}
                  mode={settings.deskApps ?? 'most'}
                  favorites={settings.favoriteApps ?? []}
                  onFavorites={(ids) => setSettings((s) => ({ ...s, favoriteApps: ids }))}
                />
              ) : undefined
            }
            onOpenChange={openChanged}
            closeKey={closeKey}
            tucked={tucked}
            dockScale={DOCK_SCALE[settings.dockSize ?? 'default'] ?? 1}
            onClosedWheel={(event) => {
              if (peekChoices.length < 2) return
              event.preventDefault()
              event.stopPropagation()
              setPeekIndex((index) => {
                const step = event.deltaY > 0 ? 1 : -1
                return (index + step + peekChoices.length) % peekChoices.length
              })
            }}
            rail={view === 'capture' || view === 'done' || view === 'reminder' || view === 'agent' ? undefined : 
              <>
                <ViewRail views={shownViews} active={view} onChange={setView} />
                {shownAgents.length > 0 && (
                  <AgentChatRailButton
                    active={view === 'agent-chat'}
                    waiting={shownAgents.some((a) => a.state === 'waiting')}
                    onClick={() => {
                      if (view === 'agent-chat') {
                        setView('glance')
                      } else {
                        setActiveChatSession(shownAgents[0] ?? null)
                        setView('agent-chat')
                      }
                    }}
                  >
                    <ClaudeGlyph size={17} state={shownAgents.some((a) => a.state === 'waiting') ? 'asking' : 'working'} color={shownAgents.some((a) => a.state === 'waiting') ? ASKING : undefined} />
                  </AgentChatRailButton>
                )}
                {(settings.clipboardHistoryEnabled ?? true) && (
                  <RailButton
                    ref={clipboardAnchorRef}
                    label="Clipboard history"
                    active={clipboardOpen}
                    layoutId="rail-clipboard"
                    onClick={() => {
                      setClipboardOpen((open) => !open)
                      setControlOpen(false)
                    }}
                  >
                    <ClipboardList size={15} />
                  </RailButton>
                )}
                {view === 'glance' && (
                  <RailButton label={editing ? 'Done editing Home' : 'Edit Home'} active={editing} layoutId="rail-edit" onClick={() => setEditingHome((e) => !e)}>
                    {editing ? <CheckIcon /> : <PencilIcon />}
                  </RailButton>
                )}
                <RailButton
                  label="Settings"
                  active={view === 'settings'}
                  layoutId="rail-settings"
                  onClick={() => {
                    void window.bridge?.invoke('settings:open')
                    if (view === 'settings') setView('glance')
                  }}
                >
                  <SettingsIcon />
                </RailButton>
              </>
            }
            expandedContent={
              <AnimatePresence mode="wait">
                <motion.div
                  key={view}
                  initial={calm ? { opacity: 0 } : { opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={calm ? { opacity: 0 } : { opacity: 0, y: -6 }}
                  transition={calm ? calmTween : { duration: 0.16, ease: [0.23, 1, 0.32, 1] }}
                  className="h-full"
                >
                  {view === 'glance' ? (
                    <AloneContext.Provider value={widths.length === 1}>
                    <div ref={stageRef} className={`relative flex h-full items-start ${widths.length === 1 && !editing ? 'justify-center' : ''}`} style={{ gap: TILE_GAP }}>


                      <CardRow
                        ids={shownCards.map((card) => card.key)}
                        editing={editing}
                        onReorder={(keys) => reorderCards(keys.flatMap((key) => shownCards.find((card) => card.key === key)?.keys ?? [key]))}
                        removable={(key) => homeShown.includes(key as WidgetId)}
                        onRemove={(key) => setHome((settings.homeWidgets ?? []).filter((x) => x !== key))}
                        render={(key) => shownCards.find((card) => card.key === key)?.node}
                      />
                      {editing && <HomeDock options={homeOptions} full={wouldFit} stage={stageRef} onAdd={addHome} />}
                    </div>
                    </AloneContext.Provider>
                  ) : view === 'reminder' && ringing ? (
                    <ReminderView
                      reminder={ringing}
                      avatar={settings.avatar}
                      photo={photo}
                      accent={accent}
                      onSnooze={() => {
                        reminders.snooze(ringing.id, 5)
                        endRing()
                      }}
                      onDismiss={() => {
                        reminders.remove(ringing.id)
                        endRing()
                      }}
                    />
                  ) : view === 'agent-chat' || view === 'agent-diff' ? (
                    <AgentChatView
                      session={activeChatSession || shownAgents[0] || null}
                      sessions={shownAgents}
                      initialTab={view === 'agent-diff' ? 'diff' : chatInitialTab}
                      onSelectSession={(s) => setActiveChatSession(s)}
                      onBack={() => setView('glance')}
                      onDecide={(id, allow, answers) => decideAgent(id, allow, answers)}
                      onOpenFile={(path, line) => {
                        void window.bridge?.invoke('agents:open-diff-file', path, line)
                      }}
                    />
                  ) : view === 'agent' && askShown ? (
                    <AgentAskView
                      key={askShown.pending?.id}
                      session={askShown}
                      others={shownAgents.filter((a) => a.pending && a.id !== askShown.id).length}
                      onDecide={(id, allow, answers) => decideAgent(id, allow, answers)}
                      onLater={laterAsk}
                    />
                  ) : view === 'done' ? (
                    <DoneView
                      timer={timer}
                      minutes={settings.focusMinutes ?? 25}
                      avatar={settings.avatar}
                      photo={photo}
                      accent={accent}
                      onDone={() => {
                        setHoldOpen(false)
                        setCloseKey((k) => k + 1)
                      }}
                    />
                  ) : view === 'capture' && capture ? (
                    <CaptureView
                      item={capture}
                      accent={accent}
                      onDone={() => {
                        setHoldOpen(false)
                        setCloseKey((k) => k + 1)
                      }}
                    />
                  ) : view === 'widgets' ? (
                    <WidgetsView ids={widgetIds} data={widgetData} sizes={settings.widgetSizes} onResize={(id, size: SizeKey) => setSettings((s) => ({ ...s, widgetSizes: { ...s.widgetSizes, [id]: size } }))} />
                  ) : view === 'files' ? (
                    <FileStrip accent={accent} dragging={dragging} onCount={setShelfCount} />
                  ) : view === 'settings' ? (
                    <SettingsPanel settings={settings} onChange={setSettings} aiLimits={aiLimits} desktimeInstalled={screenTime.installed} />
                  ) : (
                    <DeskView
                      avatar={settings.avatar}
                      photo={photo}
                      tasks={tasks}
                      timer={timer}
                      minutes={settings.focusMinutes ?? 25}
                      onMinutes={(m) => setSettings((s) => ({ ...s, focusMinutes: m }))}
                      accent={accent}
                      log={focusLog}
                      track={nowPlaying?.title ?? null}
                      playing={isPlayingAudio}
                      sleeps={settings.companionSleeps ?? 'time'}
                    />
                  )}
                </motion.div>
              </AnimatePresence>
            }
          >
            {(isOpen) =>
              !isOpen && (
                flow.active ? (
                  <FlowCapsule
                    phase={flow.phase}
                    transcript={flow.transcript}
                    audioLevel={flow.audioLevel}
                    error={flow.error}
                    onDone={() => void flow.stopAndPaste()}
                    onCancel={flow.cancel}
                  />
                ) : (
                  <CollapsedStatus
                    nowPlaying={nowPlaying}
                    tasks={tasks}
                    timer={timer}
                    avatar={showCompanion ? settings.avatar : null}
                    photo={photo}
                    right={collapsedRight}
                    screenMs={screenTime.ms}
                    limits={companionLimits}
                    privacy={privacy}
                    battery={battery}
                    moment={moment}
                    agents={shownAgents}
                    activity={activity}
                    barPeek={barPeek}
                  />
                )
              )
            }
          </NotchChassis>
        </div>
      </div>
    </React.Fragment>
  )
}
