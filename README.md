<div align="center">

<img src="resources/icon.png" alt="Blobi" width="96" />

# Blobi

**An authentic Apple Dynamic Island for Windows. Your music, focus, files, AI companions and desktop widgets — one hover away.**

[Download](#get-blobi) &nbsp;·&nbsp; [Features](#whats-inside) &nbsp;·&nbsp; [Tour](#a-tour-of-the-notch) &nbsp;·&nbsp; [Free vs Pro](#free-vs-lifetime-pro) &nbsp;·&nbsp; [Architecture](#architecture--development) &nbsp;·&nbsp; [Privacy](#privacy) &nbsp;·&nbsp; [FAQ](#faq)

<br />

<img src="resources/preview.png" alt="Blobi resting at the top of a Windows 11 desktop, showing the song playing, a focus timer, the time and battery" width="100%" />

</div>

<br />

## What is Blobi?

Blobi brings the fluid, organic feel of Apple's **Dynamic Island** to Windows 10 and 11. 

Resting subtly at the top centre of your screen, the notch silently monitors what matters in real time: active media playback, Pomodoro focus timers, Claude AI agent activity, hardware telemetry, and incoming notifications. Hover over the notch and it expands with critically damped Apple spring physics into an interactive workspace. Move away and it snaps back seamlessly into its compact pill.

Built with **Nextron (Electron + Next.js 16 + React 19 + TypeScript + Tailwind CSS v4)**, Blobi delivers hardware-accelerated 60/120 FPS animations, true continuous squircle corners, and specular acrylic frosted glass.

| Pillar | Experience |
|---|---|
| **Glanceable** | Live audio equalizer, countdowns, and satellite multitasking capsules without switching windows. |
| **Ultra-Fluid** | Apple Human Interface Guidelines spring dynamics (`stiffness: 440, damping: 28, mass: 0.75`). |
| **Zero Subscriptions** | Fair lifetime licensing with early-bird specials, powered by Dodo Payments & Microsoft Store. |
| **Secure & Offline** | Local Windows DPAPI credential caching with a 7-day conservative offline grace period. |
| **Private by Design** | No telemetry, no ad tracking, and no background profiling. Your files and tokens stay local. |

---

## A tour of the notch

### 1. Home: Everything at a Glance
Up to four customizable live cards:
- **Now Playing:** Rich album art, playback scrubbers, and smooth play/pause morphing animations.
- **Companion:** Autonomous pet reacting to focus sprints, tasks, and system time.
- **Next Task:** Quick inline todo row with strike-through completion.
- **Active Device & System Telemetry:** Live CPU, GPU, RAM, battery rings, and Wi-Fi status.

<img src="resources/screenshots/home.png" alt="The Home tab with media, companion and task cards" width="100%" />

### 2. Dynamic Satellite Islands (Multitasking Capsules)
When multiple background activities run simultaneously (such as Spotify playback + Pomodoro focus session + Claude AI agent review), the notch detaches into **dual satellite orbs** floating on either flank of the main pill. Click or hover any orb to pop open that specific context.

### 3. Real-Time Line-Synced Lyrics
Integrated with LRCLIB to deliver synchronized karaoke-style streaming lyrics for Spotify and Windows media sessions directly inside the notch with smooth typographic transitions.

### 4. AI Companion & Coding Agent Orbs
Designed for developers using Claude Code, Cursor, Codex, and terminal agents. The notch catches agent states, displaying thinking orbs (`thinking-orbs`, `bot-avatars`) and token budget telemetry right from your desktop ceiling.

<img src="resources/screenshots/companion.png" alt="Choosing a companion character and its mode in Settings" width="100%" />

### 5. Focus & Pomodoro Workspace
A dedicated Pomodoro timer paired with an inline task board, session logs, and celebration notifications. When a focus interval finishes, the notch automatically expands to celebrate your milestone.

<img src="resources/screenshots/focus.png" alt="The Focus and tasks tab" width="100%" />

### 6. The Desktop Shelf
Drag any file, screenshot, code snippet, or image directly onto the notch to park it temporarily on the Shelf. Retrieve and drag it into Slack, Discord, email, or IDEs whenever you're ready.

<img src="resources/screenshots/shelf.png" alt="The Files shelf holding dropped files" width="100%" />

### 7. Widget Matrix
A curated grid of 31 modular desktop widgets:
- **Productivity:** Calendar, World Clock, Quick Notes, Calculator, Unit Converter.
- **Hardware:** Real-time CPU, GPU, RAM, Disk I/O, Battery health gauges.
- **System:** Audio output device switcher, Network monitor, Weather forecast, Screen time summary.

<img src="resources/screenshots/widgets.png" alt="The Widgets tab" width="100%" />

### 8. Settings & Account Management
Tailor every pixel to your workflow:
- Configure card order and complications on Home.
- Switch themes between **Matte Charcoal** and **Live Frosted Glass Acrylic**.
- Manage multi-display targeting and dock alignment (Top, Bottom, Left, Right).
- View license status, registered Windows PCs, and remotely unbind inactive devices.

<img src="resources/screenshots/settings.png" alt="The Settings panel" width="100%" />

---

## Free vs. Lifetime Pro

Blobi is honest software: pay once, own forever. **Zero recurring monthly or annual subscriptions.**

| Feature | Free Edition | Lifetime Pro |
|---|:---:|:---:|
| **Notch Aesthetic** | Matte Charcoal | Live Frosted Glass Acrylic Blur |
| **Media Controls & SMTC** | Standard | Rich Artwork + Line-Synced Lyrics |
| **Multitasking Capsules** | Single Pill | Dual Dynamic Satellite Orbs |
| **Complications on Home** | Max 3 Cards | Unlimited Complications |
| **AI Coding Companion** | Standard | Real-Time Thinking Orbs & Token Limits |
| **Widget Library** | Essential Widgets | All 31 Desktop Widgets |
| **Device Activations** | 1 PC | Up to 3 Windows PCs concurrently |
| **Offline Grace Period** | Yes | 7 Days with Windows DPAPI Encryption |
| **Remote Device Unbind** | — | Web & Desktop Device Management |
| **Pricing** | **Free Forever** | **₹99 Early-Bird** (First 25 users) / **₹399 Standard** |

---

## Monetization & Licensing Engine

Blobi includes an enterprise-grade, end-to-end monetization stack:

```
                                  ┌────────────────────────┐
                                  │   Dodo Payments MoR    │
                                  │  (Hosted Card/UPI/Net) │
                                  └───────────┬────────────┘
                                              │ Webhook (HMAC-SHA256)
                                              ▼
┌────────────────────────┐       ┌────────────────────────┐
│  Web Selling Portal    │──────▶│   Supabase PostgreSQL  │
│  (Next.js 16 Web App)  │       │  (RLS + Advisory Locks)│
└────────────────────────┘       └───────────┬────────────┘
                                              │ Signed Token
                                              ▼
┌─────────────────────────────────────────────────────────┐
│               Windows Desktop Application               │
│  - Windows DPAPI Hardware Encryption (safeStorage)      │
│  - MachineGuid Hardware Fingerprinting                  │
│  - 7-Day Resilient Offline Grace Period                 │
│  - Microsoft Store Entitlement Bridge                   │
└─────────────────────────────────────────────────────────┘
```

1. **Merchant of Record**: Global compliance, tax handling, and fraud detection powered by **Dodo Payments**.
2. **Atomic Early-Bird Reservation**: PostgreSQL advisory transaction locks (`pg_advisory_xact_lock`) guarantee that exactly 25 early-bird licenses are allocated without race conditions or overselling. Expiring reservations (15–30 min) prevent slot starvation.
3. **Desktop Security**:
   - Machine fingerprints generated from Windows registry `MachineGuid` and motherboard serial.
   - Entitlements stored locally with **Windows DPAPI** (`safeStorage.encryptString`), preventing unauthorized key copying across machines.
   - Built-in 7-day offline grace period ensuring uninterrupted Pro usage without constant internet access.
4. **Microsoft Store Parity**: Standardized purchase provider abstraction (`DodoPurchaseProvider` and `MicrosoftStorePurchaseProvider`) conforming to Microsoft Store certification policies.

---

## Architecture & Development

### Monorepo Structure

```
Blobi/
├── app/                  # Electron distribution bundle & preloads
├── main/                 # Electron main process (Node.js ESM)
│   ├── license.ts        # Desktop licensing service (DPAPI + MachineGuid)
│   ├── storeProvider.ts  # Microsoft Store & Dodo entitlement abstractions
│   ├── fullscreen.ts     # Game & fullscreen window monitor
│   └── ipc/              # Type-safe IPC channels (license, media, settings)
├── renderer/             # Desktop UI (Next.js + React 19 + Framer Motion)
│   ├── components/notch/ # Notch chassis, media morphing, and satellite capsules
│   ├── components/widgets/# AccountPanel (Pro crown), DeskView, Companion
│   └── styles/globals.css# Apple squircle & frosted acrylic design tokens
├── server/               # Monetization services & webhooks
│   ├── dodo/             # Dodo Payments client & HMAC-SHA256 verification
│   ├── supabase/         # Supabase PostgreSQL client & RLS policies
│   └── services/         # MonetizationService (early-bird locking, provisioning)
├── shared/               # Shared TypeScript types & pricing configuration
│   ├── types/            # EntitlementRecord, DeviceRecord, PricingStatus
│   └── config/pricing.ts # Server-authoritative early-bird pricing rules
├── supabase/migrations/  # SQL schemas, triggers, and atomic RPC functions
├── tests/                # Automated test suite (Node.js native test runner)
│   ├── desktop_licensing.test.ts
│   └── pricing_monetization.test.ts
└── web/                  # Web Selling Portal & Customer Dashboard
    ├── pages/index.tsx   # Interactive Dynamic Island Simulator & Checkout
    ├── pages/account.tsx # Customer license & device deactivation portal
    └── styles/globals.css# Standalone Apple HIG CSS design system
```

### Running Locally

#### 1. Desktop Application (Nextron)
```bash
# Install dependencies
npm install

# Start Nextron in development mode
npm run dev
```

#### 2. Web Selling Portal
```bash
# Build the master CSS bundle
npm run build:css --prefix web

# Start the web development server on port 3000
npm run dev --prefix web
```

#### 3. Run Automated Tests
```bash
npm test
```
*Executes all 103 automated tests (licensing, agents, widgets, phone remote, and more).*

---

## Get Blobi

**Windows 10/11:** download the latest installer from **[GitHub Releases](https://github.com/KiranTejz20005/NotchForYou/releases/latest)** (`NotchForYou Setup *.exe`).

Open-source builds from **v1.1.0** include all in-app features locally with no Pro license check. Releases are published when a semver tag (for example `1.1.0`) is pushed; see `.github/workflows/release.yml`.

---

## Privacy Policy

Your desktop is your sanctuary. Blobi is designed to be local-first:

- **Zero Telemetry:** No user tracking, no session recording, and no third-party analytic SDKs.
- **Local Storage:** Todos, Pomodoro history, and widget states reside entirely within your local app data directory (`%APPDATA%\Blobi`).
- **Private Windows:** Window titles and sensitive application contents are never read or stored.
- **Explicit Network Opt-Ins:** Weather lookups and AI usage monitors only connect when explicitly enabled with user-provided API keys.

---

## Frequently Asked Questions

**Does Blobi slow down gaming or 3D rendering?**  
No. When any DirectX, Vulkan, or OpenGL application enters exclusive fullscreen or borderless fullscreen, Blobi automatically hides its window and throttles rendering to zero CPU/GPU overhead.

**How many computers can I activate with Lifetime Pro?**  
Each Lifetime Pro license permits up to **3 Windows PCs** running concurrently. You can view your active PCs and remotely unbind old hardware anytime via **Settings → Account** or through the web dashboard.

**What happens if I lose internet access?**  
Blobi features a 7-day cryptographic offline grace period. Your entitlement token is locally signed and encrypted with Windows DPAPI, allowing full Pro access while offline or traveling.

**Can I transfer my license from the website to the Microsoft Store?**  
Yes. Signing in with your purchased account email in the desktop application synchronizes your lifetime entitlement regardless of which platform delivered the binary.

---

## Support & Community

- **Bug Reports & Feedback:** [Open an issue on GitHub](https://github.com/KiranTejz20005/NotchForYou/issues)
- **Email Support:** support@devezio.tech

---

<div align="center">
  <sub>Copyright &copy; 2026 Devezio.tech. Desktop app released under the <a href="LICENSE">MIT License</a>.</sub>
</div>
