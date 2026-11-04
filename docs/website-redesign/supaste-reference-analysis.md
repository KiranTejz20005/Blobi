# Supaste Reference Website Reverse-Engineering & Analysis

## 1. Reference Overview & Executive Summary

- **Reference URL**: [https://www.supaste.com/](https://www.supaste.com/)
- **Product**: Supaste — Clipboard History Manager for Mac & iOS
- **Design Philosophy**: High-craft Scandinavian / Apple HIG-inspired brutalist-clean minimalism. Characterized by expansive whitespace, ultra-subtle off-white background tints (`#f7f7f7` / `#fafafa`), razor-thin borders (`#e3e3e3` / `rgba(0,0,0,0.06)`), continuous squircle corner radiuses (20px–32px), tight display typography, and smooth, physics-based springs.
- **Engine**: Framer (React-based, using Motion primitives).

---

## 2. Visual Design System

### A. Color Palette & Surfaces

| Token | Value | Purpose |
|---|---|---|
| Background Canvas | `#f7f7f7` (light off-white) | Neutral, non-distracting foundation giving content breathing room |
| Card / Container Surface | `#ffffff` | Pure white elevated surfaces with clean boundary contrast |
| Subtle Surface / Tag Fill | `#f0f0f0` / `#ebebeb` | Pills, category tags, unselected tab pills |
| Primary Text | `#0d0d0d` / `#111827` | Crisp high-contrast black for headings and prominent labels |
| Body / Muted Text | `#4b5563` / `#6b7280` | Readable neutral gray for descriptions and metadata |
| Micro Border | `#e3e3e3` / `rgba(0,0,0,0.07)` | 1px clean crisp delineation without heavy shadows |
| Accent Blue (Primary Brand) | `#0080ff` / `#0070f3` | Links, active pills, notification badges, interactive highlights |
| Accent Glow / Tint | `#e6f0fc` / `rgba(0,128,255,0.08)` | Hover states, pill highlight tints, subtle card glow |
| Dark Button Surface | `#0d0d0d` (hover `#262626`) | High-priority conversion buttons (Download / Purchase) |

### B. Typography Hierarchy

| Role | Font Family | Weight | Size (Desktop) | Line Height | Tracking |
|---|---|---|---|---|---|
| Large Hero Headline | `Inter Display`, sans-serif | 700 / 800 (Bold) | 68px – 84px | 1.05 – 1.08 | `-0.035em` |
| Editorial Subtitle / Accent | `Instrument Serif`, serif | 400 (Italic) | 56px – 72px | 1.1 | `-0.02em` |
| Section Headings (H2) | `Inter Display`, sans-serif | 700 (Bold) | 40px – 52px | 1.12 | `-0.025em` |
| Feature Card Titles (H3) | `Inter Display`, sans-serif | 600 / 700 | 28px – 34px | 1.2 | `-0.02em` |
| Persona / Card Headings (H4) | `Inter Display`, sans-serif | 600 (Semibold) | 18px – 20px | 1.3 | `-0.01em` |
| Eyebrow / Pill Badge | `Fragment Mono` / `Inter` | 600 (Semibold) | 12px – 13px | 1.0 | `+0.04em` (caps) / normal |
| Body Text | `Inter`, sans-serif | 400 / 450 | 16px – 18px | 1.6 | normal |
| Metadata & Microcopy | `Inter`, sans-serif | 500 (Medium) | 13px – 14px | 1.4 | normal |

### C. Container Widths & Spacing Tokens

- **Maximum Page Container**: `1240px` (with `px-4 sm:px-6 lg:px-8` responsive gutters).
- **Hero Max Width**: Headline constrained to `max-w-4xl`, body text constrained to `max-w-xl` to `max-w-2xl`.
- **Vertical Rhythm**:
  - Section-to-section spacing: `py-20 sm:py-28 lg:py-32`.
  - Headline-to-body spacing: `mt-4 sm:mt-6`.
  - Content-to-mockup spacing: `mt-10 sm:mt-14`.
- **Card Padding**:
  - Large showcase cards: `p-8 sm:p-12`.
  - Feature/Persona cards: `p-6 sm:p-8`.
- **Border Radiuses**:
  - Outer cards: `rounded-[28px]` or `rounded-[32px]`.
  - Inner cards / floating widgets: `rounded-[18px]` to `rounded-[22px]`.
  - Buttons & pills: `rounded-full` (`9999px`).

### D. Surfaces, Borders & Shadows

- **Elevation 1 (Cards)**:
  `box-shadow: 0 1px 3px rgba(0,0,0,0.02), 0 8px 24px -4px rgba(0,0,0,0.04); border: 1px solid #e3e3e3;`
- **Elevation 2 (Floating Desktop Mockups)**:
  `box-shadow: 0 25px 60px -15px rgba(0,0,0,0.12), 0 10px 25px -10px rgba(0,0,0,0.06); border: 1px solid rgba(0,0,0,0.08);`
- **Glassmorphism / Frosted Surface (Navbar & Badges)**:
  `background: rgba(255, 255, 255, 0.82); backdrop-filter: blur(16px) saturate(180%); border: 1px solid rgba(0,0,0,0.07);`

---

## 3. Motion & Animation Language

- **Initial Load Entrance**:
  - Navbar slides down smoothly (`y: -20` to `y: 0`, opacity 0 to 1).
  - Hero eyebrow badge reveals with subtle scale-up.
  - Headline lines stagger in with `y: 24` to `y: 0`, duration 0.6s, ease `[0.16, 1, 0.3, 1]` (custom cubic bezier) or critically damped spring (`stiffness: 300, damping: 28`).
  - Hero mockup floats in with gentle scale (`scale: 0.96` to `1.0`, `y: 30` to `0`).
- **Scroll-Triggered Reveals**:
  - Elements animate once when scrolling into view (`whileInView`, `viewport: { once: true, margin: "-80px" }`).
  - Subtle upward translation (`y: 20` to `y: 0`) and fade (`opacity: 0` to `1`).
  - Staggered child cards: `staggerChildren: 0.08`.
- **Interactive Micro-Interactions**:
  - Buttons: Smooth scale `whileTap={{ scale: 0.98 }}`, hover lift `whileHover={{ y: -1 }}`.
  - Floating Mockup Hover: Gentle tilt or subtle shadow deepening.
  - FAQ Accordion: Smooth height animation (`height: "auto"`) with chevron rotation (`rotate: 180deg`).
- **Accessibility**:
  - Full `@media (prefers-reduced-motion)` bypass. All transforms zeroed out; opacities transition cleanly or instantly.

---

## 4. Mapping: Supaste Reference to NotchForYou Sections

| Supaste Reference Section | Visual Archetype | NotchForYou Corresponding Section | Content Preserved |
|---|---|---|---|
| **Sticky Frosted Navbar** | Floating pill with logo, navigation links, and primary download pill | **Notch Navbar** | Brand logo, Feature links, Free/Pro links, FAQ link, Download CTA button, Info modal trigger |
| **Centered Hero with Large Headline & Floating Mockup** | 2-line punchy editorial headline, muted subtext, dual CTA, platform badge, centered realistic desktop mockup with floating pills | **Notch Hero** | Headline "Apple Dynamic Island. Crafted for Windows.", Subtitle, Download Free / Lifetime Pro CTAs, platform specs ("Windows 10 & 11", "One-Time ₹99", "Zero Subscriptions") |
| **Awards & Trust Badges** | CSS Design Awards, Product Hunt, App of the Day badges | **Award Badges** | CSS Design Awards, Product Hunt #1 Product of the Day, Windows Developer Awards |
| **Horizontal Pill Filter Tags** | Pill tags highlighting core attributes in a clean row | **Feature Tags & Highlights** | "Windows 10 & 11", "Free Forever", "Lifetime License", "Local-First Privacy" + Feature tags |
| **Split Feature Section 1 (Showcase + Text)** | Large rounded card with deep-dive screenshot & feature explanation | **Feature Group 1 (Dynamic Island & Now Playing)** | Dynamic Island core experience + Now Playing media controls with real screenshots |
| **Editorial Testimonial Quote Banner** | Wide minimalist quote block with author name, role, 5-star rating | **Testimonial 1 (Media & Sound)** | "Music, right where you need it." + LRCLIB lyrics description + Zero Window Switching |
| **Split Feature Section 2 (Deep Dive Cards)** | Two-column cards showing rich feature capabilities | **Feature Group 2 (Lyrics & Focus Pomodoro)** | Real-time synchronized lyrics + Focus Pomodoro timer with real screenshots |
| **Editorial Testimonial Quote Banner 2** | Clean quote block emphasizing productivity / deep work | **Testimonial 2 (Deep Work)** | "Your focus session stays visible." + Native Windows Bezel + Pomodoro sprint accountability |
| **Split Feature Section 3 & 4 (Capabilities)** | Alternating rich cards with visual mockups and tag badges | **Feature Group 3 & 4 (AI Companion, Satellites, Shelf, Pet)** | Claude Code/Cursor/Codex support, Satellite Islands, Desktop Shelf drag & drop, Companion mascot |
| **Feature Grid (Capabilities Matrix)** | Clean multi-card grid highlighting modular features | **Feature Group 5 (Widgets, Telemetry, Themes, Multi-Screen)** | 31 Desktop widgets, Hardware telemetry, Matte vs Frosted Acrylic customization, Multi-monitor support |
| **Persona Grid ("Built for everything you copy")** | 3-column / 2-row grid of audience cards with icons | **Audience Grid ("Built for who you are")** | Developers, AI Power Users, Students, Creators, Productivity Enthusiasts, Multitaskers |
| **Pricing Section ("One price. Lifetime access.")** | Side-by-side tier comparison with early bird banner, feature checkmarks, and lifetime license details | **Pricing Section** | Free Edition vs Lifetime Pro (₹99 early bird / ₹399 standard, 25 spots, 3 PCs, all features checklist) |
| **FAQ Accordion** | Expandable clean questions with clear answers and border dividers | **FAQ Section** | All 13 comprehensive FAQs (Windows compatibility, privacy, offline grace, refund, etc.) |
| **Pre-Footer CTA Banner** | Big contrast card with final value proposition and download button | **Pre-Footer CTA** | "Dynamic Island for Windows." + Instant download + lifetime license |
| **Footer** | Multi-column footer with brand, navigation, legal links, copyright | **Footer** | Navigation links, legal links (Privacy, Terms, Telemetry, Refund, Contact modal triggers), copyright |
