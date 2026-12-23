import React from 'react'
import { CalendarDays, CircleDollarSign, CloudSun, Droplet, Globe, Newspaper, Timer } from 'lucide-react'
import { COINS, CURRENCIES, DEFAULT_COINS, DEFAULT_WIDGETS, MAX_CITIES, MAX_COINS, NEWS_SOURCES, WIDGETS, WORLD_CITIES } from '../../../lib/widgets'
import { cardCount, MAX_CARDS } from '../../../lib/glance'
import { WidgetArranger } from '../../widgets/WidgetArranger'
import { Callout, Chips, Disclosure, Group, Row, Segmented, Stepper, SubHeading, TextField } from '../controls'
import { CitySearch, LinkField } from '../fields'
import { GitHubOptions } from './GitHubOptions'
import type { SettingsCtx } from '../context'

/** The first part of a place's name: "Mumbai, Maharashtra, India" is "Mumbai". */
const cityOf = (name: string) => name.split(',')[0]

/**
 * Which widgets are on Home, their order and their sizes, then each widget that
 * has options of its own as a folded card. A card whose widget still needs a city,
 * a link or a date says so, so what is left to set up is visible without opening them.
 */
export const WidgetsSection: React.FC<{ ctx: SettingsCtx }> = ({ ctx }) => {
  const { settings, set, onChange, desktimeInstalled, aiCards, allWidgets, citiesOn } = ctx
  const coins = settings.cryptoCoins ?? DEFAULT_COINS
  const newsSource = NEWS_SOURCES.find((s) => s.id === settings.newsFeed)
  const goal = settings.waterGoal ?? 8

  return (
    <>
      <WidgetArranger
        home={settings.homeWidgets ?? []}
        all={allWidgets}
        full={(id) => cardCount({ ...settings, homeWidgets: [...(settings.homeWidgets ?? []), id] }, aiCards) > MAX_CARDS}
        unavailable={(id) => (id === 'screen' && !desktimeInstalled) || (id === 'agents' && settings.showAgents !== true)}
        detail={(id) => (id === 'agents' && settings.showAgents !== true ? 'Turn on Claude sessions in Glance settings' : undefined)}
        onHome={(ids) =>
          onChange({
            ...settings,
            homeWidgets: ids,
            // Whatever is on Home shows in the Widgets tab too; the order follows what was arranged here.
            widgets: [...new Set([...(settings.widgets ?? DEFAULT_WIDGETS), ...ids])],
            cardOrder: settings.cardOrder ? [...settings.cardOrder.filter((k) => !WIDGETS.some((w) => w.id === k)), ...ids] : settings.cardOrder,
          })
        }
        onAll={(ids) => set('widgetOrder', ids)}
        sizes={settings.widgetSizes}
        onSize={(id, size) => set('widgetSizes', { ...settings.widgetSizes, [id]: size })}
      />

      <SubHeading>Widget options</SubHeading>
      <Callout>Widgets that use the internet stay off it until you set them up here, and only ask for what they need.</Callout>

      <Disclosure
        id="opt-weather"
        title="Weather"
        icon={<CloudSun size={14} strokeWidth={2.2} />}
        tint="bg-ios-teal"
        status={settings.weatherPlace ? cityOf(settings.weatherPlace.name) : 'Choose a city'}
        todo={!settings.weatherPlace}
      >
        <Group note="Also used by Air quality and Sunrise & sunset. The city you search for goes to Photon (OpenStreetMap data), and its location to MET Norway for the forecast, only while one of these widgets is on. Weather data from MET Norway (CC BY 4.0); air quality from Open-Meteo.">
          <Row title="City" below={<CitySearch place={settings.weatherPlace} onPick={(place) => set('weatherPlace', place)} />} />
          <Row title="Units">
            <Segmented
              id="temp-unit"
              options={[
                { id: 'c', label: '°C' },
                { id: 'f', label: '°F' },
              ] as const}
              value={settings.tempUnit ?? 'c'}
              onChange={(v) => set('tempUnit', v)}
            />
          </Row>
        </Group>
      </Disclosure>

      <Disclosure
        id="opt-events"
        title="Events"
        icon={<CalendarDays size={14} strokeWidth={2.2} />}
        tint="bg-ios-red"
        status={settings.icsUrl ? 'Connected' : 'Add a link'}
        todo={!settings.icsUrl}
      >
        <Group note="Paste the private link to your calendar (Google: Settings, your calendar, Secret address in iCal format; Outlook and iCloud: publish the calendar and copy the ICS link). It stays on this PC and is fetched only while an Events, Calendar or Agenda widget is on. Anyone with the link can read the calendar, so keep it private.">
          <Row title="Calendar link" below={<LinkField value={settings.icsUrl} label="Calendar link" placeholder="https://calendar.google.com/…/basic.ics" webcal onCommit={(value) => set('icsUrl', value || undefined)} />} />
        </Group>
      </Disclosure>

      <GitHubOptions />

      <Disclosure
        id="opt-news"
        title="News"
        icon={<Newspaper size={14} strokeWidth={2.2} />}
        tint="bg-ios-pink"
        status={newsSource ? newsSource.label : settings.newsFeed ? 'Custom feed' : 'Pick a source'}
        todo={!settings.newsFeed}
      >
        <Group note="Headlines come straight from the publisher's own RSS feed, only while this widget is on. Pick one, or paste any RSS or Atom link.">
          <Row
            title="Source"
            below={
              <div className="flex w-full flex-col gap-2">
                <Chips
                  options={NEWS_SOURCES.map((source) => ({ id: source.id, label: source.label }))}
                  value={settings.newsFeed ? [settings.newsFeed] : []}
                  onToggle={(id) => set('newsFeed', settings.newsFeed === id ? undefined : id)}
                />
                <LinkField value={settings.newsFeed} label="News feed link" placeholder="Or paste a feed link, https://…" onCommit={(value) => set('newsFeed', value || undefined)} />
              </div>
            }
          />
        </Group>
      </Disclosure>

      <Disclosure
        id="opt-crypto"
        title="Crypto"
        icon={<CircleDollarSign size={14} strokeWidth={2.2} />}
        tint="bg-ios-orange"
        status={`${coins.length} ${coins.length === 1 ? 'coin' : 'coins'} · ${(settings.cryptoCurrency ?? 'usd').toUpperCase()}`}
      >
        <Group note={`Prices from CoinGecko's public API, only while this widget is on. Up to ${MAX_COINS} coins.`}>
          <Row
            title="Coins"
            below={
              <Chips
                options={COINS.map((coin) => ({ id: coin.id, label: coin.label, disabled: !coins.includes(coin.id) && coins.length >= MAX_COINS }))}
                value={coins}
                onToggle={(id) => {
                  const next = coins.includes(id) ? coins.filter((c) => c !== id) : [...coins, id]
                  if (next.length) set('cryptoCoins', next)
                }}
              />
            }
          />
          <Row title="Currency">
            <Segmented id="crypto-currency" options={CURRENCIES.map((c) => ({ id: c.id, label: c.label }))} value={settings.cryptoCurrency ?? 'usd'} onChange={(v) => set('cryptoCurrency', v)} />
          </Row>
        </Group>
      </Disclosure>

      <Disclosure id="opt-world" title="World clock" icon={<Globe size={14} strokeWidth={2.2} />} tint="bg-ios-blue" status={`${citiesOn.length} ${citiesOn.length === 1 ? 'city' : 'cities'}`}>
        <Group note={`Up to ${MAX_CITIES} cities.`}>
          <Row
            title="Cities"
            below={
              <Chips
                options={WORLD_CITIES.map((city) => ({ id: city.zone, label: city.label, disabled: !citiesOn.includes(city.zone) && citiesOn.length >= MAX_CITIES }))}
                value={citiesOn}
                onToggle={(zone) => {
                  const next = citiesOn.includes(zone) ? citiesOn.filter((z) => z !== zone) : [...citiesOn, zone]
                  if (next.length) set('worldClocks', next)
                }}
              />
            }
          />
        </Group>
      </Disclosure>

      <Disclosure
        id="opt-countdown"
        title="Countdown"
        icon={<Timer size={14} strokeWidth={2.2} />}
        tint="bg-ios-indigo"
        status={settings.countdownDate ? settings.countdownLabel || settings.countdownDate : 'Set a date'}
        todo={!settings.countdownDate}
      >
        <Group>
          <Row title="Name">
            <TextField label="Countdown name" value={settings.countdownLabel ?? ''} maxLength={20} placeholder="Birthday" align="right" width="w-[150px]" onCommit={(value) => set('countdownLabel', value)} />
          </Row>
          <Row title="Date">
            <input
              type="date"
              aria-label="Countdown date"
              value={settings.countdownDate ?? ''}
              onClick={(event) => event.stopPropagation()}
              onChange={(event) => set('countdownDate', event.target.value)}
              className="t-callout h-[28px] rounded-[8px] bg-white/[0.08] px-2 !font-normal text-white outline-none [color-scheme:dark] focus:bg-white/[0.12] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]"
            />
          </Row>
        </Group>
      </Disclosure>

      <Disclosure id="opt-water" title="Water" icon={<Droplet size={14} strokeWidth={2.2} />} tint="bg-ios-blue" status={`${goal} glasses a day`}>
        <Group>
          <Row title="Daily goal" detail="Glasses of 250 ml">
            <Stepper label="daily goal" value={goal} min={1} max={20} onChange={(v) => set('waterGoal', v)} />
          </Row>
        </Group>
      </Disclosure>
    </>
  )
}
