//! Which widgets are on Home, their order and sizes, then each widget that has options of its own
//! as a folded card. One that still needs a city, a link or a date says so
//! (`sections/WidgetsSection.tsx`).
use super::controls::{callout, card, chips, row, segmented, stepper, sub_heading, Chip, Disclosure};
use super::fields::{city_search, date_field, link_field, TextField};
use super::{github::github, toggled, Ctx};
use crate::data::settings::Settings;
use crate::kit::js;
use crate::kit::widgets::{def, ordered_widgets, COINS, CURRENCIES, DEFAULT_COINS, MAX_CITIES, MAX_COINS, NEWS_SOURCES, WORLD_CITIES};
use crate::views::glance::widget_arranger::{widget_arranger, Arranger};
use blobi_ui::ui::*;
use std::rc::Rc;

fn sign(name: &str) -> Node {
    icon_stroke(name, 14.0, 2.2)
}
fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
/// `list` with `id` put in or taken out, unless that empties it.
fn kept(list: &[String], id: &str) -> Vec<String> {
    let next = toggled(list, id);
    if next.is_empty() {
        list.to_vec()
    } else {
        next
    }
}

fn arranger(cx: &Cx, c: &Ctx) -> Node {
    let agents = c.s.show_agents;
    let ctx = c.clone();
    let sizes = c.chosen.clone();
    widget_arranger(
        cx,
        Arranger {
            home: c.s.home_widgets.clone(),
            all: ordered_widgets(c.s.widget_order.as_deref().unwrap_or_default()),
            sizes: c.s.widget_sizes.clone(),
            full: Rc::new(move |id| ctx.full_with(|s| s.home_widgets.push(id.into()))),
            unavailable: Rc::new(move |id| id == "agents" && !agents),
            detail: Rc::new(move |id| (id == "agents" && !agents).then(|| "Turn on Claude sessions in Glance settings".into())),
            on_home: Rc::new({
                let chosen = c.chosen.clone();
                move |ids| chosen.change(|s| put_on_home(s, ids))
            }),
            on_all: Rc::new({
                let chosen = c.chosen.clone();
                move |ids| chosen.change(|s| s.widget_order = Some(ids))
            }),
            on_size: Rc::new(move |id, size| {
                sizes.change(|s| {
                    s.widget_sizes.get_or_insert_default().insert(id.into(), size.key().into());
                })
            }),
        },
    )
}
/// Whatever is on Home shows in the Widgets tab too; the order follows what was arranged here.
fn put_on_home(s: &mut Settings, ids: Vec<String>) {
    for id in &ids {
        if !s.widgets.contains(id) {
            s.widgets.push(id.clone());
        }
    }
    if let Some(order) = &mut s.card_order {
        order.retain(|k| def(k).is_none());
        order.extend(ids.iter().cloned());
    }
    s.home_widgets = ids;
}

pub fn widgets(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("WidgetsSection");
    let s = &c.s;
    let coins = s.crypto_coins.clone().unwrap_or_else(|| DEFAULT_COINS.map(String::from).to_vec());
    let currency = s.crypto_currency.as_deref().unwrap_or("usd");
    let source = NEWS_SOURCES.iter().find(|n| Some(n.0) == s.news_feed.as_deref());
    let goal = s.water_goal.unwrap_or(8.0);

    let weather = Disclosure {
        id: "opt-weather",
        title: "Weather",
        icon: sign("CloudSun"),
        tint: "bg-ios-teal",
        // "Mumbai, Maharashtra, India" is "Mumbai".
        status: s.weather_place.as_ref().map_or("Choose a city", |p| p.name.split(',').next().unwrap_or_default()).into(),
        todo: s.weather_place.is_none(),
    }
    .view(cx, |cx| {
        let chosen = c.chosen.clone();
        card(
            Some("Also used by Air quality and Sunrise & sunset. The city you search for goes to Photon (OpenStreetMap data), and its location to MET Norway for the forecast, only while one of these widgets is on. Weather data from MET Norway (CC BY 4.0); air quality from Open-Meteo."),
            vec![
                row("City").below(city_search(cx, s.weather_place.as_ref(), move |p| chosen.change(|s| s.weather_place = Some(p)))).view(cx, nothing()),
                row("Units").view(cx, segmented("temp-unit", &[("c", "°C"), ("f", "°F")], &s.temp_unit, c.pick(|s, v| s.temp_unit = v.into()))),
            ],
        )
    });
    let link = s.ics_url.as_deref().filter(|u| !u.is_empty());
    let events = Disclosure { id: "opt-events", title: "Events", icon: sign("CalendarDays"), tint: "bg-ios-red", status: if link.is_some() { "Connected" } else { "Add a link" }.into(), todo: link.is_none() }.view(cx, |cx| {
        let chosen = c.chosen.clone();
        let field = link_field(cx, "Calendar link", link, "https://calendar.google.com/…/basic.ics", true, move |v| chosen.change(|s| s.ics_url = v));
        card(
            Some("Paste the private link to your calendar (Google: Settings, your calendar, Secret address in iCal format; Outlook and iCloud: publish the calendar and copy the ICS link). It stays on this PC and is fetched only while an Events, Calendar or Agenda widget is on, or Next event (in Home) is. Anyone with the link can read the calendar, so keep it private."),
            row("Calendar link").below(field).view(cx, nothing()),
        )
    });
    let feed = s.news_feed.as_deref().filter(|u| !u.is_empty());
    let status = match (source, feed) {
        (Some(n), _) => n.1,
        (_, Some(_)) => "Custom feed",
        _ => "Pick a source",
    };
    let news = Disclosure { id: "opt-news", title: "News", icon: sign("Newspaper"), tint: "bg-ios-pink", status: status.into(), todo: feed.is_none() }.view(cx, |cx| {
        let chosen = c.chosen.clone();
        let sources = chips(NEWS_SOURCES.iter().map(|n| Chip::new(n.0, n.1)), feed.as_slice(), c.pick(|s, id| s.news_feed = if s.news_feed.as_deref() == Some(id) { None } else { Some(id.into()) }));
        let field = link_field(cx, "News feed link", feed, "Or paste a feed link, https://…", false, move |v| chosen.change(|s| s.news_feed = v));
        card(
            Some("Headlines come straight from the publisher's own RSS feed, only while this widget is on. Pick one, or paste any RSS or Atom link."),
            row("Source").below(div("flex w-full flex-col gap-2").child(sources).child(field)).view(cx, nothing()),
        )
    });
    let status = format!("{} · {}", counted(coins.len(), "coin", "coins"), currency.to_uppercase());
    let crypto = Disclosure { id: "opt-crypto", title: "Crypto", icon: sign("CircleDollarSign"), tint: "bg-ios-orange", status, todo: false }.view(cx, |cx| {
        let offer = COINS.iter().map(|k| Chip { disabled: coins.len() >= MAX_COINS && !coins.iter().any(|x| x == k.0), ..Chip::new(k.0, k.1) });
        let (coins, now) = (coins.clone(), coins.clone());
        card(
            Some(&format!("Prices from CoinGecko's public API, only while this widget is on. Up to {MAX_COINS} coins.")),
            vec![
                row("Coins").below(chips(offer.collect::<Vec<_>>(), &now, c.pick(move |s, id| s.crypto_coins = Some(kept(&coins, id))))).view(cx, nothing()),
                row("Currency").view(cx, segmented("crypto-currency", &CURRENCIES, currency, c.pick(|s, v| s.crypto_currency = Some(v.into())))),
            ],
        )
    });
    let cities = &s.world_clocks;
    let world = Disclosure { id: "opt-world", title: "World clock", icon: sign("Globe"), tint: "bg-ios-blue", status: counted(cities.len(), "city", "cities"), todo: false }.view(cx, |cx| {
        let offer = WORLD_CITIES.iter().map(|z| Chip { disabled: cities.len() >= MAX_CITIES && !cities.iter().any(|x| x == z.0), ..Chip::new(z.0, z.1) });
        card(Some(&format!("Up to {MAX_CITIES} cities.")), row("Cities").below(chips(offer, cities, c.pick(|s, id| s.world_clocks = kept(&s.world_clocks, id)))).view(cx, nothing()))
    });
    let status = [&s.countdown_label, &s.countdown_date].into_iter().find(|v| !v.is_empty()).filter(|_| !s.countdown_date.is_empty()).map_or("Set a date", |v| v);
    let countdown = Disclosure { id: "opt-countdown", title: "Countdown", icon: sign("Timer"), tint: "bg-ios-indigo", status: status.into(), todo: s.countdown_date.is_empty() }.view(cx, |cx| {
        let name = TextField { label: "Countdown name", value: &s.countdown_label, placeholder: "Birthday", password: false, max: Some(20), class: "w-[150px] text-right" };
        let set = c.pick(|s, v| s.countdown_label = v.into());
        card(None, vec![row("Name").view(cx, name.view(cx, move |v| set(&v))), row("Date").view(cx, date_field(cx, "Countdown date", &s.countdown_date, c.pick(|s, v| s.countdown_date = v.into())))])
    });
    let water = Disclosure { id: "opt-water", title: "Water", icon: sign("Droplet"), tint: "bg-ios-blue", status: format!("{} glasses a day", js::num(goal)), todo: false }.view(cx, |cx| {
        let chosen = c.chosen.clone();
        card(None, row("Daily goal").detail("Glasses of 250 ml").view(cx, stepper("daily goal", goal, 1.0, 20.0, move |v| chosen.change(|s| s.water_goal = Some(v)))))
    });
    group().child(arranger(cx, c)).child(sub_heading("Widget options")).child(callout("Widgets that use the internet stay off it until you set them up here, and only ask for what they need.")).child(vec![
        weather,
        events,
        github(cx),
        news,
        crypto,
        world,
        countdown,
        water,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_on_home_shows_in_the_tab_and_the_order() {
        let v = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let mut s = Settings { widgets: v(&["clock"]), card_order: Some(v(&["clock", "media"])), ..Default::default() };
        put_on_home(&mut s, v(&["water", "clock"]));
        assert_eq!((s.widgets, s.card_order, s.home_widgets), (v(&["clock", "water"]), Some(v(&["media", "water", "clock"])), v(&["water", "clock"])));
    }

    #[test]
    fn the_last_one_stays() {
        let one = ["bitcoin".to_string()];
        assert_eq!(kept(&one, "bitcoin"), one);
        assert_eq!(kept(&one, "solana"), ["bitcoin", "solana"]);
        assert_eq!([counted(1, "coin", "coins"), counted(3, "coin", "coins")], ["1 coin", "3 coins"]);
    }
}
