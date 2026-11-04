import React, { useEffect, useState } from 'react'
import Head from 'next/head'
import { motion, AnimatePresence } from 'motion/react'
import {
  Check,
  Crown,
  Download,
  HelpCircle,
  Laptop,
  Lock,
  ShieldCheck,
  Sparkles,
  Terminal,
  Volume2,
  X,
  Zap,
  Flame,
  ArrowRight
} from 'lucide-react'
import type { PricingStatus } from '../../shared/types/monetization'
import { Navbar } from '../components/Navbar'
import { Hero } from '../components/Hero'
import { AwardBadges } from '../components/AwardBadges'
import { FeatureTags } from '../components/FeatureTags'
import { FeatureVideoCard } from '../components/FeatureVideoCard'
import { Testimonial } from '../components/Testimonial'
import { CustomCategoriesCard } from '../components/CustomCategoriesCard'
import { AudienceGrid } from '../components/AudienceGrid'
import { PricingSection } from '../components/PricingSection'
import { FAQSection } from '../components/FAQSection'
import { Footer } from '../components/Footer'
import { DownloadModal } from '../components/DownloadModal'
import { InfoModal, InfoModalTab } from '../components/InfoModal'
import { BLOBI_FEATURES } from '../data/content'

const appleSpring = { type: 'spring' as const, stiffness: 380, damping: 28, mass: 0.8 }

export default function HomePage() {
  const [pricing, setPricing] = useState<PricingStatus>({
    earlyBirdActive: true,
    earlyBirdTotal: 25,
    earlyBirdUsed: 0,
    earlyBirdRemaining: 25,
    priceInCents: 9900,
    currency: 'INR',
    displayPrice: '₹99',
    standardPrice: '₹399',
    planType: 'pro_lifetime',
  })

  const [downloadModalOpen, setDownloadModalOpen] = useState(false)
  const [infoModalOpen, setInfoModalOpen] = useState(false)
  const [activeInfoTab, setActiveInfoTab] = useState<InfoModalTab>('contact')
  const [showCheckoutModal, setShowCheckoutModal] = useState(false)
  const [customerEmail, setCustomerEmail] = useState('')
  const [customerName, setCustomerName] = useState('')
  const [checkoutLoading, setCheckoutLoading] = useState(false)
  const [checkoutError, setCheckoutError] = useState<string | null>(null)

  // Fetch authoritative server pricing
  useEffect(() => {
    fetch('/api/pricing')
      .then((res) => res.json())
      .then((data: PricingStatus) => {
        if (data && typeof data.priceInCents === 'number') {
          setPricing(data)
        }
      })
      .catch(() => {})
  }, [])

  const handleStartCheckout = (e: React.FormEvent) => {
    e.preventDefault()
    if (!customerEmail) return
    setCheckoutLoading(true)
    setCheckoutError(null)

    fetch('/api/checkout', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        userId: `web_${Date.now()}_${Buffer.from(customerEmail).toString('hex').slice(0, 10)}`,
        customerEmail,
        customerName: customerName || customerEmail.split('@')[0],
        returnUrl: `${window.location.origin}/checkout/success`,
      }),
    })
      .then((res) => res.json())
      .then((data: { checkoutUrl?: string; error?: string }) => {
        if (data.checkoutUrl) {
          window.location.href = data.checkoutUrl
        } else {
          setCheckoutError(data.error || 'Failed to start checkout. Please try again.')
          setCheckoutLoading(false)
        }
      })
      .catch((err) => {
        setCheckoutError((err as Error).message || 'Network error occurred')
        setCheckoutLoading(false)
      })
  }

  const openDownloadModal = () => {
    setDownloadModalOpen(true)
  }

  const openInfoModal = (tab: InfoModalTab) => {
    setActiveInfoTab(tab)
    setInfoModalOpen(true)
  }

  // Group features around benefit showcase cards
  const featureGroup1 = BLOBI_FEATURES.slice(0, 2) // 1: Dynamic Island, 2: Now Playing
  const featureGroup2 = BLOBI_FEATURES.slice(2, 4) // 3: Lyrics, 4: Focus
  const featureGroup3 = BLOBI_FEATURES.slice(4, 6) // 5: AI Companion, 6: Satellite Islands
  const featureGroup4 = BLOBI_FEATURES.slice(6, 8) // 7: Desktop Shelf, 8: Companion Pet
  const featureGroup5 = BLOBI_FEATURES.slice(8, 12) // 9: Widgets, 10: Telemetry, 11: Customization, 12: Multi-Monitor

  return (
    <div className="min-h-screen bg-[#f7f7f7] text-[#0d0d0d] font-sans selection:bg-[#0080ff] selection:text-white antialiased">
      <Head>
        <title>Blobi — Dynamic Island for Windows | Lifetime Pro</title>
        <meta
          name="description"
          content="Transform your Windows desktop with an authentic Apple Dynamic Island. Music, focus timer, desktop shelf, and live AI companions. One-time payment, lifetime access."
        />
        <meta property="og:title" content="Blobi — Dynamic Island for Windows" />
        <meta
          property="og:description"
          content="Music, focus sessions, AI companions, files, and 31 desktop widgets inside one beautifully animated Dynamic Island for Windows."
        />
        <meta name="twitter:card" content="summary_large_image" />
      </Head>

      {/* Floating Supaste Navigation */}
      <Navbar onDownloadClick={openDownloadModal} onOpenInfoModal={openInfoModal} />

      {/* Hero Section */}
      <Hero onDownloadClick={openDownloadModal} />

      {/* Main Content Area */}
      <main id="features" className="relative z-20">
        {/* Award / Product Badges Row */}
        <AwardBadges />

        {/* Feature Tags & Subtitle */}
        <FeatureTags />

        {/* Features 1 & 2 */}
        {featureGroup1.map((feat) => (
          <FeatureVideoCard
            key={feat.id}
            id={feat.id}
            title={feat.title}
            subtitle={feat.subtitle}
            description={feat.description}
            tag={feat.tag}
            visualType={feat.visualType}
          />
        ))}

        {/* Benefit Card 1: Music */}
        <Testimonial
          benefit="Media & Sound"
          tagline="Music, right where you need it."
          detail="Switch tracks, adjust volume, and sing along to synchronized LRCLIB lyrics without ever minimizing your active IDE, browser, or game."
          authorTitle="Zero Window Switching"
        />

        {/* Features 3 & 4 */}
        {featureGroup2.map((feat) => (
          <FeatureVideoCard
            key={feat.id}
            id={feat.id}
            title={feat.title}
            subtitle={feat.subtitle}
            description={feat.description}
            tag={feat.tag}
            visualType={feat.visualType}
          />
        ))}

        {/* Benefit Card 2: Deep Work */}
        <Testimonial
          benefit="Deep Work"
          tagline="Your focus session stays visible."
          detail="A subtle countdown ring keeps you accountable during 25-minute Pomodoro sprints while quietly resting on your screen bezel."
          authorTitle="Native Windows Bezel"
        />

        {/* Features 5 & 6 */}
        {featureGroup3.map((feat) => (
          <FeatureVideoCard
            key={feat.id}
            id={feat.id}
            title={feat.title}
            subtitle={feat.subtitle}
            description={feat.description}
            tag={feat.tag}
            visualType={feat.visualType}
          />
        ))}

        {/* Benefit Card 3: AI Developer Telemetry */}
        <Testimonial
          benefit="AI Telemetry"
          tagline="AI coding activity at a glance."
          detail="See real-time thinking states and token consumption from Claude Code, Cursor, and Codex as companion capsules hover seamlessly."
          authorTitle="Subtle Companion Telemetry"
        />

        {/* Features 7 & 8 */}
        {featureGroup4.map((feat) => (
          <FeatureVideoCard
            key={feat.id}
            id={feat.id}
            title={feat.title}
            subtitle={feat.subtitle}
            description={feat.description}
            tag={feat.tag}
            visualType={feat.visualType}
          />
        ))}

        {/* Benefit Card 4: Personalized Workflow */}
        <Testimonial
          benefit="Personalized Workflow"
          tagline="A workspace that feels like yours."
          detail="Park temporary screenshots, run 31 desktop widgets, and customize your notch with themes tailored to your Windows desktop."
          authorTitle="Crafted for Windows 10 & 11"
        />

        {/* Features 9 through 12 */}
        {featureGroup5.map((feat) => (
          <FeatureVideoCard
            key={feat.id}
            id={feat.id}
            title={feat.title}
            subtitle={feat.subtitle}
            description={feat.description}
            tag={feat.tag}
            visualType={feat.visualType}
          />
        ))}

        {/* Dual Cards: 31 Curated Desktop Widgets Showcase */}
        <CustomCategoriesCard />

        {/* Audience Grid: Built for everything you do on Windows */}
        <AudienceGrid />

        {/* Pricing Section: Free Edition vs ₹99 Early-Bird Lifetime Pro */}
        <PricingSection onDownloadClick={() => setShowCheckoutModal(true)} />

        {/* FAQ Section: 13 Blobi FAQs */}
        <FAQSection />
      </main>

      {/* Footer */}
      <Footer onDownloadClick={openDownloadModal} onOpenInfoModal={openInfoModal} />

      {/* Download Modal Dialog */}
      <DownloadModal
        isOpen={downloadModalOpen}
        onClose={() => setDownloadModalOpen(false)}
      />

      {/* In-Theme Info & Legal Pages Modal (Contact, Roadmap, Privacy, Terms, Portal) */}
      <InfoModal
        isOpen={infoModalOpen}
        initialTab={activeInfoTab}
        onClose={() => setInfoModalOpen(false)}
      />

      {/* Checkout Modal Dialog */}
      <AnimatePresence>
        {showCheckoutModal && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-md"
          >
            <div className="absolute inset-0" onClick={() => setShowCheckoutModal(false)} />
            <motion.div
              initial={{ scale: 0.95, opacity: 0, y: 15 }}
              animate={{ scale: 1, opacity: 1, y: 0 }}
              exit={{ scale: 0.95, opacity: 0, y: 15 }}
              transition={appleSpring}
              className="relative w-full max-w-md bg-white border border-[#e3e3e3] rounded-[32px] p-6 sm:p-8 shadow-2xl z-10 text-left"
            >
              <button
                type="button"
                onClick={() => setShowCheckoutModal(false)}
                className="absolute right-5 top-5 p-2 rounded-full text-zinc-400 hover:text-zinc-700 hover:bg-zinc-100 transition cursor-pointer"
              >
                <X size={18} />
              </button>

              <div className="flex items-center gap-2 text-xs font-bold text-[#0080ff] uppercase tracking-wider mb-2">
                <Flame size={14} />
                <span>Lifetime Pro Early-Bird</span>
              </div>

              <h3 className="text-2xl font-bold text-[#0d0d0d] mb-1">
                Unlock Blobi Lifetime Pro
              </h3>
              <p className="text-[#4b5563] text-sm mb-6">
                One-time purchase of {pricing.displayPrice}. 3 concurrent PC activations, all 31 widgets, live lyrics, and future updates included.
              </p>

              {checkoutError && (
                <div className="mb-4 rounded-xl border border-red-200 bg-red-50 p-3 text-xs text-red-600">
                  {checkoutError}
                </div>
              )}

              <form onSubmit={handleStartCheckout} className="space-y-4">
                <div>
                  <label htmlFor="customer-email" className="block text-xs font-semibold text-zinc-700 mb-1.5">
                    Email Address (for license delivery)
                  </label>
                  <input
                    id="customer-email"
                    type="email"
                    required
                    value={customerEmail}
                    onChange={(e) => setCustomerEmail(e.target.value)}
                    placeholder="you@example.com"
                    className="w-full px-4 py-3 rounded-2xl bg-[#f7f7f7] border border-[#e3e3e3] text-sm text-[#0d0d0d] placeholder:text-zinc-400 focus:outline-none focus:border-[#0080ff] focus:bg-white transition"
                  />
                </div>

                <div>
                  <label htmlFor="customer-name" className="block text-xs font-semibold text-zinc-700 mb-1.5">
                    Your Name (Optional)
                  </label>
                  <input
                    id="customer-name"
                    type="text"
                    value={customerName}
                    onChange={(e) => setCustomerName(e.target.value)}
                    placeholder="Alex Smith"
                    className="w-full px-4 py-3 rounded-2xl bg-[#f7f7f7] border border-[#e3e3e3] text-sm text-[#0d0d0d] placeholder:text-zinc-400 focus:outline-none focus:border-[#0080ff] focus:bg-white transition"
                  />
                </div>

                <div className="pt-2">
                  <button
                    type="submit"
                    disabled={checkoutLoading}
                    className="w-full py-3.5 rounded-full bg-[#0d0d0d] hover:bg-[#262626] text-white font-bold text-sm tracking-tight transition shadow-lg flex items-center justify-center gap-2 cursor-pointer disabled:opacity-50"
                  >
                    {checkoutLoading ? (
                      <span>Redirecting to Dodo Payments...</span>
                    ) : (
                      <>
                        <span>Continue to Payment ({pricing.displayPrice})</span>
                        <ArrowRight size={14} />
                      </>
                    )}
                  </button>
                </div>
              </form>

              <div className="mt-4 flex items-center justify-center gap-1.5 text-[11px] text-[#71717a]">
                <ShieldCheck size={13} className="text-emerald-600" />
                <span>14-day money-back guarantee · 256-bit encrypted checkout</span>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
