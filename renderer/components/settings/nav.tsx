import React from 'react'
import { Smartphone, Sparkles } from 'lucide-react'
import { CompanionIcon, HomeIcon, HourglassIcon, LookIcon, SettingsIcon, WidgetsIcon } from '../ui/DockIcons'

/** The blocks of settings; a sidebar section shows one or more of them. */
export type PartId = 'account' | 'usage' | 'glance' | 'widgets' | 'companion' | 'phone' | 'closed' | 'apps' | 'tabs' | 'look' | 'general'
export type SectionId = 'account' | 'usage' | 'notch' | 'widgets' | 'companion' | 'phone' | 'layout' | 'general'

/** Few sections, enough to take in at once, each with its coloured square as in
 *  System Settings. A block marked `more` stays folded until opened, so the page
 *  opens on what most people change. */
export const SECTIONS: { id: SectionId; label: string; blurb: string; tint: string; icon: React.ReactNode; parts: { id: PartId; title: string; more?: boolean }[] }[] = [
  { id: 'account', label: 'Account & Pro', blurb: 'Manage your lifetime Pro license and devices.', tint: 'bg-gradient-to-tr from-[#0A84FF] to-[#5E5CE6] text-white shadow-[0_2px_8px_rgba(10,132,255,0.3)]', icon: <Sparkles size={14} strokeWidth={2.4} />, parts: [{ id: 'account', title: '' }] },
  { id: 'notch', label: 'Home', blurb: 'What shows on Home and on the closed notch.', tint: 'bg-gradient-to-tr from-[#0A84FF] to-[#5AC8FA] text-white shadow-[0_2px_8px_rgba(10,132,255,0.35)]', icon: <HomeIcon solid size={14} />, parts: [{ id: 'glance', title: 'Cards' }, { id: 'closed', title: 'Closed notch' }] },
  { id: 'widgets', label: 'Widgets', blurb: 'Pick what lives on Home, and in what order.', tint: 'bg-gradient-to-tr from-[#5E5CE6] to-[#7D7AFF] text-white shadow-[0_2px_8px_rgba(94,92,230,0.35)]', icon: <WidgetsIcon solid size={14} />, parts: [{ id: 'widgets', title: '' }] },
  { id: 'companion', label: 'Companion', blurb: 'The little friend that lives in your notch.', tint: 'bg-gradient-to-tr from-[#34C759] to-[#30D158] text-white shadow-[0_2px_8px_rgba(52,199,89,0.35)]', icon: <CompanionIcon solid size={14} />, parts: [{ id: 'companion', title: '' }] },
  { id: 'phone', label: 'Phone Remote', blurb: 'Approve terminal permissions from your mobile browser.', tint: 'bg-gradient-to-tr from-[#30B0C7] to-[#00C7BE] text-white shadow-[0_2px_8px_rgba(48,176,199,0.35)]', icon: <Smartphone size={14} strokeWidth={2.4} />, parts: [{ id: 'phone', title: '' }] },
  { id: 'layout', label: 'Look', blurb: 'How the notch looks, and where it sits.', tint: 'bg-gradient-to-tr from-[#BF5AF2] to-[#DA8FFF] text-white shadow-[0_2px_8px_rgba(191,90,242,0.35)]', icon: <LookIcon solid size={14} />, parts: [{ id: 'look', title: '' }, { id: 'tabs', title: 'Tabs', more: true }, { id: 'apps', title: 'Apps bar', more: true }] },
  { id: 'usage', label: 'Screen time', blurb: 'How long you used this PC, and which apps.', tint: 'bg-gradient-to-tr from-[#64D2FF] to-[#5E5CE6] text-white shadow-[0_2px_8px_rgba(100,210,255,0.35)]', icon: <HourglassIcon solid size={14} />, parts: [{ id: 'usage', title: '' }] },
  { id: 'general', label: 'General', blurb: 'Startup, shortcuts, updates and your layout.', tint: 'bg-gradient-to-tr from-[#8E8E93] to-[#AEAEB2] text-white shadow-[0_2px_8px_rgba(142,142,147,0.35)]', icon: <SettingsIcon solid size={14} />, parts: [{ id: 'general', title: '' }] },
]
