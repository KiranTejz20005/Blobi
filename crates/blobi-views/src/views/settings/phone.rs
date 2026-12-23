//! The phone page (`PhoneRemoteSection.tsx`): send files to the phone, pair it, see what came and
//! went. Asking `phone:get-info` is what starts the phone's server, so it is asked only while this
//! page is open.
use crate::data::read;
use crate::kit::js::{fixed, num};
use crate::kit::time::{local, say, Fmt};
use crate::kit::{body, fluid, picture, press};
use blobi_ui::ui::*;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Info {
    url: String,
    ip: String,
    port: u32,
    qr_data_url: String,
    client_count: u32,
    global_sharing: Option<bool>,
    public_url: Option<String>,
    public_qr_data_url: Option<String>,
}
impl Info {
    fn global(&self) -> bool {
        self.global_sharing == Some(true)
    }
    fn public(&self) -> Option<&str> {
        self.public_url.as_deref().filter(|u| self.global() && !u.is_empty())
    }
    fn port(&self) -> String {
        if self.port == 0 {
            String::new()
        } else {
            self.port.to_string()
        }
    }
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Transfer {
    id: String,
    name: String,
    size: f64,
    mime_type: String,
    /// `mobile` or `laptop`.
    sender: String,
    timestamp: i64,
    file_path: Option<String>,
}
impl Transfer {
    fn media(&self) -> bool {
        ["image/", "video/", "audio/"].iter().any(|k| self.mime_type.starts_with(k))
    }
    fn glyph(&self) -> Node {
        let (name, class) = match self.mime_type.split('/').next() {
            Some("image") => ("Image", "text-purple-400"),
            Some("video") => ("Video", "text-blue-400"),
            Some("audio") => ("Music", "text-pink-400"),
            _ if self.mime_type.is_empty() => ("FileText", "text-zinc-400"),
            _ => ("FileText", "text-zinc-300"),
        };
        icon(name, 16.0).class(class)
    }
}
fn format_bytes(bytes: f64) -> String {
    if bytes < 1.0 {
        return "0 B".into();
    }
    let i = ((bytes.ln() / 1024f64.ln()).floor() as usize).min(4);
    let n: f64 = fixed(bytes / 1024f64.powi(i as i32), 1).parse().unwrap_or(0.0);
    format!("{} {}", num(n), ["B", "KB", "MB", "GB", "TB"][i])
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    AirDrop,
    Pairing,
    History,
}
#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Media,
    Docs,
}

/// What the page knows, and what its buttons do.
#[derive(Clone)]
struct Phone {
    app: App,
    info: State<Option<Info>>,
    loading: State<bool>,
    transfers: State<Vec<Transfer>>,
    tab: State<Tab>,
    filter: State<Filter>,
    /// Files are held over the page.
    over: State<bool>,
    sending: State<bool>,
    regenerating: State<bool>,
    switching: State<bool>,
    copied: State<bool>,
    copied_public: State<bool>,
}
impl Phone {
    fn new(cx: &Cx) -> Phone {
        let me = Phone {
            app: cx.app(),
            info: cx.state(|| None),
            loading: cx.state(|| true),
            transfers: cx.state(Vec::new),
            tab: cx.state(|| Tab::AirDrop),
            filter: cx.state(|| Filter::All),
            over: cx.state(|| false),
            sending: cx.state(|| false),
            regenerating: cx.state(|| false),
            switching: cx.state(|| false),
            copied: cx.state(|| false),
            copied_public: cx.state(|| false),
        };
        let load = {
            let me = me.clone();
            move || {
                me.load_info();
                me.load_transfers();
            }
        };
        cx.effect((), load.clone());
        cx.interval((), 2.8, load);
        cx.on("phone:file-received", {
            let me = me.clone();
            move |_| me.load_transfers()
        });
        me
    }
    /// Asks something that answers with the phone's state; `busy` is on until it does.
    fn ask_info(&self, channel: &str, args: Vec<Value>, busy: &State<bool>) {
        let (info, busy) = (self.info.clone(), busy.clone());
        busy.set(true);
        self.app.ask(channel, args, move |v| {
            if let Some(v) = read(&v) {
                info.set(Some(v));
            }
            busy.set(false);
        });
    }
    fn load_info(&self) {
        let me = self.clone();
        self.app.ask("phone:get-info", vec![], move |v| {
            if let Some(v) = read(&v) {
                me.info.set(Some(v));
            }
            me.loading.set(false);
        });
    }
    fn load_transfers(&self) {
        let transfers = self.transfers.clone();
        self.app.ask("phone:get-transfers", vec![], move |v| {
            if let Some(v) = read(&v) {
                transfers.set(v);
            }
        });
    }
    /// With no paths the app asks which files.
    fn send(&self, args: Vec<Value>) {
        let me = self.clone();
        self.sending.set(true);
        self.app.ask("phone:send-file", args, move |_| {
            me.load_transfers();
            me.sending.set(false);
        });
    }
    fn copy(&self, text: &str, copied: &State<bool>) {
        self.app.copy(text);
        copied.set(true);
        let copied = copied.clone();
        self.app.after(2.0, move || copied.set(false));
    }
    fn copy_link(&self, info: &Info) -> impl Fn(&mut Ev) + use<> {
        let (me, public, url) = (self.clone(), info.public().map(String::from), info.url.clone());
        move |_| match &public {
            Some(u) => me.copy(u, &me.copied_public),
            None if !url.is_empty() => me.copy(&url, &me.copied),
            None => {}
        }
    }
    fn on_file(&self, channel: &'static str, path: &str) -> impl Fn(&mut Ev) + use<> {
        let (app, path) = (self.app.clone(), path.to_string());
        move |_| app.invoke(channel, vec![json!(path)])
    }
    fn show(&self, tab: Tab) -> impl Fn(&mut Ev) + use<> {
        let to = self.tab.clone();
        move |_| to.set(tab)
    }
}
/// A button that gives a little when pressed.
fn pushed(class: &'static str) -> Node {
    button(class).while_tap(pose().scale(0.96)).transition(press())
}

fn hero(p: &Phone, info: &Info) -> Node {
    let global = info.global();
    let pc = div("flex items-center gap-3.5")
        .child(
            div("relative flex h-12 w-12 items-center justify-center rounded-2xl bg-gradient-to-b from-white/[0.12] to-white/[0.04] border border-white/[0.15] shadow-inner")
                .child(icon("Monitor", 22.0).class("text-white/90"))
                .child(
                    span("absolute -bottom-1 -right-1 flex h-3 w-3")
                        .child(span("animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75"))
                        .child(span("relative inline-flex rounded-full h-3 w-3 bg-emerald-500")),
                ),
        )
        .child(
            div("")
                .child(
                    div("flex items-center gap-2")
                        .child(span("font-bold text-[14.5px] text-white tracking-tight").child("PC Workstation"))
                        .child(span("px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-500/15 text-emerald-400 border border-emerald-500/30").child("Online")),
                )
                .child(self::p("text-xs text-white/50 font-mono mt-0.5").child(&info.ip).child(":").child(info.port())),
        );
    let beam = div("hidden lg:flex flex-col items-center justify-center gap-1.5 px-4 flex-1 max-w-xs")
        .child(
            div("relative flex items-center justify-center w-full")
                .child(div("h-[2px] w-full rounded-full").class(if global {
                    "bg-gradient-to-r from-blue-400 via-indigo-500 to-emerald-400 animate-pulse"
                } else {
                    "bg-gradient-to-r from-emerald-500/40 via-blue-500/60 to-purple-500/40"
                }))
                .child(div("absolute flex items-center justify-center h-7 w-7 rounded-full bg-black/60 border border-blue-400/40 backdrop-blur-md shadow-[0_0_15px_rgba(10,132,255,0.4)]").child(if global {
                    icon("Globe", 13.0).class("text-emerald-400 animate-pulse")
                } else {
                    icon("Radio", 13.0).class("text-blue-400 animate-pulse")
                })),
        )
        .child(span("text-[10px] font-semibold text-white/60 uppercase tracking-widest text-center truncate").child(if global { "AirDrop Global Anycast Edge" } else { "AirDrop Local LAN Streaming" }));
    let phone = div("flex items-center justify-between md:justify-end gap-3.5")
        .child(
            div("flex items-center gap-3")
                .child(
                    div("text-right hidden sm:block")
                        .child(div("flex items-center justify-end gap-1.5").child(span("font-bold text-[14.5px] text-white tracking-tight").child("Mobile Remote")).child(
                            span("px-2 py-0.5 rounded-full text-[10px] font-semibold bg-blue-500/15 text-blue-400 border border-blue-500/30").child(if info.client_count > 0 {
                                format!("{} Active", info.client_count)
                            } else {
                                "Ready".into()
                            }),
                        ))
                        .child(self::p("text-xs text-white/50 mt-0.5").child("Dynamic Island & AirDrop")),
                )
                .child(
                    div("relative flex h-12 w-12 items-center justify-center rounded-2xl bg-gradient-to-b from-blue-500/20 to-blue-500/05 border border-blue-400/30 shadow-inner text-blue-300")
                        .child(icon("Smartphone", 22.0))
                        .child(span("absolute -top-1 -right-1 flex h-2.5 w-2.5").child(span("relative inline-flex rounded-full h-2.5 w-2.5 bg-blue-400"))),
                ),
        )
        .child(
            pushed("flex items-center justify-center h-9 w-9 rounded-xl bg-white/[0.07] hover:bg-white/[0.14] border border-white/[0.1] text-white/70 hover:text-white transition-colors cursor-pointer")
                .while_hover(pose().scale(1.05))
                .title("Reset Pairing Token")
                .disabled(p.regenerating.get())
                .on_click({
                    let p = p.clone();
                    move |_| p.ask_info("phone:regenerate-token", vec![], &p.regenerating)
                })
                .child(icon("RotateCw", 14.0).class_if(p.regenerating.get(), "animate-spin")),
        );
    div("relative overflow-hidden rounded-[26px] bg-gradient-to-b from-white/[0.07] via-white/[0.03] to-transparent p-5 border border-white/[0.12] backdrop-blur-2xl shadow-[0_16px_40px_rgba(0,0,0,0.6)]")
        .layout()
        .transition(body())
        .child(div("pointer-events-none absolute -top-24 -left-24 h-56 w-56 rounded-full bg-blue-500/20 blur-3xl"))
        .child(div("pointer-events-none absolute -bottom-24 -right-24 h-56 w-56 rounded-full bg-purple-500/15 blur-3xl"))
        .child(div("relative flex flex-col md:flex-row md:items-center justify-between gap-5").child(pc).child(beam).child(phone))
}

fn tabs(p: &Phone) -> Node {
    let tab = |tab: Tab, glyph: &str, tint: &'static str, name: Node| {
        let on = p.tab.get() == tab;
        button("relative flex items-center justify-center gap-2 flex-1 py-2 rounded-[13px] text-xs font-semibold transition-colors cursor-pointer outline-none")
            .class(if on { "text-white" } else { "text-white/55 hover:text-white/85" })
            .on_click(p.show(tab))
            .child(on.then(|| {
                span("absolute inset-0 rounded-[13px] bg-gradient-to-b from-white/[0.18] to-white/[0.08] border border-white/[0.18] shadow-[0_4px_16px_rgba(0,0,0,0.4)]").shared("phoneRemoteTab").transition(body())
            }))
            .child(icon(glyph, 13.0).class("relative z-10").class(tint))
            .child(name.class("relative z-10"))
    };
    div("flex items-center justify-between gap-3 p-1.5 rounded-[18px] bg-white/[0.04] border border-white/[0.08] backdrop-blur-xl").child(
        div("flex items-center gap-1 flex-1")
            .child(tab(Tab::AirDrop, "Radio", "text-blue-400", span("").child("AirDrop Transfer")))
            .child(tab(Tab::Pairing, "QrCode", "text-purple-400", span("").child("Pairing & QR")))
            .child(tab(Tab::History, "Layers", "text-emerald-400", span("").child("Transfers (").child(p.transfers.with(Vec::len).to_string()).child(")"))),
    )
}

/// Drop files here, or browse for them.
fn target(p: &Phone) -> Node {
    let (over, sending) = (p.over.get(), p.sending.get());
    let rings = div("pointer-events-none absolute inset-0 flex items-center justify-center overflow-hidden")
        .child(div("rounded-full border border-blue-400/20").class(if over { "h-72 w-72 animate-airdrop-pulse" } else { "h-52 w-52 opacity-40" }))
        .child(div("rounded-full border border-blue-400/25").class(if over { "h-96 w-96 animate-airdrop-pulse [animation-delay:1.2s]" } else { "h-72 w-72 opacity-25" }));
    let buttons = div("flex flex-wrap items-center justify-center gap-3 mt-2")
        .child(
            pushed("flex items-center gap-2 px-5 py-2.5 rounded-full bg-gradient-to-r from-blue-500 to-blue-600 hover:from-blue-400 hover:to-blue-500 text-xs font-bold text-white shadow-lg shadow-blue-500/35 transition-all cursor-pointer")
                .while_hover(pose().scale(1.04))
                .disabled(sending)
                .on_click({
                    let p = p.clone();
                    move |_| p.send(vec![])
                })
                .child(icon("UploadCloud", 14.0).class_if(sending, "animate-spin"))
                .child(span("").child(if sending { "Streaming File…" } else { "Browse & Send Files" })),
        )
        .child(
            pushed("flex items-center gap-2 px-4 py-2.5 rounded-full bg-white/[0.08] hover:bg-white/[0.14] border border-white/[0.14] text-xs font-semibold text-white/85 transition-colors cursor-pointer")
                .while_hover(pose().scale(1.04))
                .on_click({
                    let app = p.app.clone();
                    move |_| app.invoke("phone:open-drops-folder", vec![])
                })
                .child(icon("FolderOpen", 14.0))
                .child(span("").child("Open Drops Folder")),
        );
    div("relative overflow-hidden rounded-[26px] p-7 border-2 border-dashed transition-all duration-300 backdrop-blur-2xl")
        .class(if over { "border-blue-400 bg-blue-500/15 shadow-[0_0_50px_rgba(10,132,255,0.3)] scale-[1.01]" } else { "border-white/[0.14] hover:border-white/[0.22] bg-gradient-to-b from-white/[0.05] to-black/40" })
        .on_drag_over({
            let over = p.over.clone();
            move |ev| {
                ev.prevent();
                ev.stop();
                over.set(true);
            }
        })
        .on_drag_leave({
            let over = p.over.clone();
            move |ev| {
                ev.stop();
                over.set(false);
            }
        })
        .on_drop({
            let p = p.clone();
            move |ev| {
                ev.prevent();
                ev.stop();
                p.over.set(false);
                let paths: Vec<_> = ev.files.iter().map(|f| f.to_string_lossy().into_owned()).collect();
                if !paths.is_empty() {
                    p.send(vec![json!(paths)]);
                }
            }
        })
        .child(rings)
        .child(
            div("relative flex flex-col items-center text-center gap-3")
                .child(
                    div("flex h-16 w-16 items-center justify-center rounded-3xl bg-gradient-to-b from-blue-500 to-blue-600 text-white shadow-[0_12px_30px_rgba(10,132,255,0.45)] border border-blue-400/40")
                        .while_hover(pose().scale(1.08))
                        .while_tap(pose().scale(0.96))
                        .transition(press())
                        .child(icon("UploadCloud", 30.0).class_if(over, "animate-bounce")),
                )
                .child(
                    div("").child(h3("text-base font-bold text-white tracking-tight").child(if over { "Drop to Immediately AirDrop to Phone" } else { "AirDrop Photos, 4K Videos & Files" })).child(
                        self::p("text-xs text-white/50 max-w-sm mt-1").child("Drag and drop any file directly here, or use the buttons below. Multi-gigabyte media streams instantly over Wi-Fi without size limits."),
                    ),
                )
                .child(buttons),
        )
}

fn recent(p: &Phone, list: &[Transfer]) -> Node {
    let card = |t: &Transfer| {
        let from_phone = t.sender == "mobile";
        let open = t.file_path.as_deref().filter(|f| !f.is_empty()).map(|path| {
            div("flex items-center gap-1")
                .child(
                    button("px-2.5 py-1 rounded-lg bg-white/[0.08] hover:bg-white/[0.16] text-[11px] font-semibold text-white transition-colors cursor-pointer").on_click(p.on_file("phone:open-file", path)).child("Open"),
                )
                .child(
                    button("p-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] text-white/60 hover:text-white transition-colors cursor-pointer")
                        .title("Show in Explorer")
                        .on_click(p.on_file("phone:show-in-folder", path))
                        .child(icon("ExternalLink", 12.0)),
                )
        });
        div("flex items-center justify-between p-3 rounded-2xl bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.08] transition-all")
            .key(&t.id)
            .child(
                div("flex items-center gap-3 min-w-0 pr-2").child(div("h-9 w-9 rounded-xl bg-white/[0.07] flex items-center justify-center shrink-0").child(t.glyph())).child(
                    div("flex flex-col min-w-0").child(span("text-xs font-semibold text-white truncate").title(t.name.clone()).child(&t.name)).child(
                        div("flex items-center gap-1.5 text-[10px] text-white/45")
                            .child(span("").child(format_bytes(t.size)))
                            .child(span("").child("•"))
                            .child(span(if from_phone { "text-emerald-400" } else { "text-blue-400" }).child(if from_phone { "Received" } else { "Sent" })),
                    ),
                ),
            )
            .child(open)
    };
    div("flex flex-col gap-2.5 mt-2")
        .child(
            div("flex items-center justify-between text-xs text-white/50 px-1 font-semibold uppercase tracking-wider").child(span("").child("Recent AirDrops")).child(
                button("text-blue-400 hover:text-blue-300 transition-colors cursor-pointer").css("text-transform:none").on_click(p.show(Tab::History)).child("View all (").child(list.len().to_string()).child(") →"),
            ),
        )
        .child(div("grid grid-cols-1 md:grid-cols-2 gap-2").children(list.iter().take(4).map(card)))
}

fn airdrop(p: &Phone) -> Node {
    let list = p.transfers.get();
    let progress = p.sending.get().then(|| {
        div("overflow-hidden rounded-2xl bg-black/50 border border-blue-500/30 p-4 shadow-xl")
            .initial(pose().opacity(0).height(0))
            .animate(pose().opacity(1).height("auto"))
            .child(
                div("flex items-center justify-between text-xs mb-2")
                    .child(span("font-semibold text-white").child("Streaming Outbound AirDrop…"))
                    .child(span("text-blue-400 font-mono animate-pulse").child("High-Speed Wi-Fi")),
            )
            .child(div("h-2 w-full overflow-hidden rounded-full bg-white/10").child(div("h-full w-full rounded-full bg-gradient-to-r from-blue-500 via-emerald-400 to-blue-500 animate-airdrop-shimmer")))
    });
    div("flex flex-col gap-4").child(target(p)).child(progress).child((!list.is_empty()).then(|| recent(p, &list)))
}

/// Sharing past the local network, through a public address.
fn sharing(p: &Phone, info: &Info) -> Node {
    let (global, busy) = (info.global(), p.switching.get());
    let badge = if global {
        span("flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-500/20 text-emerald-400 border border-emerald-500/30")
            .child(span("h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"))
            .child("Cloudflare Anycast Active")
    } else {
        span("px-2 py-0.5 rounded-full text-[10px] font-semibold bg-white/10 text-white/50").child("Local Wi-Fi Only")
    };
    let about =
        div("flex items-center gap-3.5")
            .child(
                div("flex h-11 w-11 items-center justify-center rounded-2xl border transition-all")
                    .class(if global { "bg-gradient-to-tr from-blue-500 to-indigo-600 text-white border-blue-400/40 shadow-[0_0_20px_rgba(10,132,255,0.4)]" } else { "bg-white/[0.06] border-white/10 text-white/50" })
                    .child(icon("Globe", 22.0).class_if(global, "animate-pulse")),
            )
            .child(div("").child(div("flex items-center gap-2").child(h4("text-sm font-bold text-white tracking-tight").child("Global AirDrop & Public Tunnel")).child(badge)).child(
                self::p("text-xs text-white/55 mt-0.5 max-w-xl").child("Share files with friends anywhere in the world (1,000+ km away) over high-speed HTTPS. Zero router configuration or port forwarding needed."),
            ));
    let toggle = button("relative inline-flex h-7 w-13 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-colors duration-200 ease-in-out focus:outline-none")
        .class(if global { "bg-blue-500" } else { "bg-white/20" })
        .label("Global AirDrop & Public Tunnel")
        .pressed(global)
        .disabled(busy)
        .on_click({
            let p = p.clone();
            move |_| p.ask_info("phone:toggle-global-sharing", vec![json!(!global)], &p.switching)
        })
        .child(span("pointer-events-none inline-block h-6 w-6 transform rounded-full bg-white shadow-lg ring-0 transition duration-200 ease-in-out").class(if global { "translate-x-6" } else { "translate-x-0" }));
    let link = info.public().map(|url| {
        let copied = p.copied_public.get();
        div("mt-4 pt-4 border-t border-white/[0.08] flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3")
            .initial(pose().opacity(0).height(0))
            .animate(pose().opacity(1).height("auto"))
            .child(
                div("flex items-center gap-2 px-3 py-2 rounded-xl bg-black/60 border border-blue-500/30 flex-1 min-w-0")
                    .child(icon("Globe", 14.0).class("text-blue-400 shrink-0"))
                    .child(span("font-mono text-xs text-white/90 truncate select-all flex-1").child(url)),
            )
            .child(
                pushed("flex items-center justify-center gap-1.5 px-4 py-2 rounded-xl bg-gradient-to-r from-blue-500 to-indigo-600 hover:from-blue-600 hover:to-indigo-700 text-xs font-semibold text-white shadow-md transition-all cursor-pointer shrink-0")
                    .on_click(p.copy_link(info))
                    .child(if copied { icon("Check", 14.0).class("text-white") } else { icon("Share2", 14.0) })
                    .child(span("").child(if copied { "Copied Public Link!" } else { "Copy Link for Friend" })),
            )
    });
    div("p-5 rounded-[24px] bg-gradient-to-r from-blue-500/10 via-indigo-500/10 to-purple-500/10 border border-blue-400/25 backdrop-blur-2xl")
        .child(
            div("flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4")
                .child(about)
                .child(div("flex items-center gap-3 shrink-0").child(busy.then(|| span("text-[11px] text-blue-300 font-medium animate-pulse").child("Configuring edge tunnel…"))).child(toggle)),
        )
        .child(link)
}

fn pairing(cx: &Cx, p: &Phone, info: &Info) -> Node {
    let global = info.global();
    let code = info.public_qr_data_url.as_deref().filter(|q| global && !q.is_empty()).unwrap_or(&info.qr_data_url);
    let qr = div("flex flex-col items-center justify-center p-6 rounded-[26px] bg-gradient-to-b from-white/[0.06] to-white/[0.02] border border-white/[0.1] backdrop-blur-2xl text-center")
        .child(div("relative p-3.5 bg-white rounded-3xl shadow-[0_12px_40px_rgba(0,0,0,0.8)] mb-3").child(match picture(cx, code) {
            Some(pic) => img(Some(pic), "w-44 h-44 rounded-2xl block"),
            None => div("w-44 h-44 bg-zinc-100 flex items-center justify-center text-zinc-400 text-xs").child("Generating QR…"),
        }))
        .child(
            div("flex items-center gap-1.5")
                .child(span("text-xs font-bold text-white").child("Scan with Camera"))
                // `py-0.2` is not a class Tailwind makes.
                .child(global.then(|| span("px-1.5 rounded-full text-[9px] font-bold bg-blue-500/20 text-blue-400").child("Worldwide"))),
        )
        .child(span("text-[11px] text-white/45 mt-0.5").child(if global { "Works on cellular 4G/5G or any Wi-Fi anywhere in the world" } else { "Instant local pairing • Connect devices on the same Wi-Fi" }));
    let fact =
        |glyph: &str, tint: &str, text: Node| div("flex items-center gap-2 text-xs").class(if global { "text-white/70" } else { "text-white/60" }).child(icon(glyph, 14.0).class(tint).class("shrink-0")).child(text);
    let facts = if global {
        vec![
            fact("Globe", "text-emerald-400", span("").child("Routing: ").child(strong("text-white/95").child("Cloudflare Anycast Edge Network"))),
            fact("ShieldCheck", "text-blue-400", span("").child("End-to-end encrypted TLS 1.3 tunnel")),
            fact("Zap", "text-amber-400", span("").child("Gigabit streaming transfers worldwide")),
        ]
    } else {
        vec![
            fact("Wifi", "text-blue-400", span("").child("Local IPv4: ").child(strong("font-mono text-white/90").child(&info.ip).child(":").child(info.port()))),
            fact("ShieldCheck", "text-emerald-400", span("").child("Cryptographic token handshake verification")),
            fact("HardDrive", "text-purple-400", span("").child("Zero Internet dependency · Pure Wi-Fi local bridge")),
        ]
    };
    let copied = if global { &p.copied_public } else { &p.copied }.get();
    let url = match info.public() {
        Some(u) => u,
        None if info.url.is_empty() => "Waiting for network…",
        None => &info.url,
    };
    let address = div("flex flex-col justify-between p-6 rounded-[26px] bg-gradient-to-b from-white/[0.06] to-white/[0.02] border border-white/[0.1] backdrop-blur-2xl")
        .child(
            div("flex flex-col gap-3")
                .child(span("text-xs font-bold text-white/50 uppercase tracking-wider").child(if global { "Global Public Edge URL" } else { "Direct LAN Pairing URL" }))
                .child(div("flex items-center gap-2 p-2.5 rounded-2xl bg-black/50 border border-white/[0.12]").child(span("font-mono text-xs text-white/85 truncate select-all flex-1 pl-1").child(url)).child(
                    pushed("p-2 rounded-xl bg-white/10 hover:bg-white/20 text-white/70 hover:text-white transition-colors cursor-pointer shrink-0").title("Copy Link").on_click(p.copy_link(info)).child(if copied {
                        icon("Check", 14.0).class("text-emerald-400")
                    } else {
                        icon("Copy", 14.0)
                    }),
                ))
                .child(div("flex flex-col gap-2.5 mt-2").child(facts)),
        )
        .child(
            div("pt-4 border-t border-white/[0.08] mt-4 flex items-center justify-between text-xs text-white/50")
                .child(span("").child("Active Connected Devices"))
                .child(span("font-bold text-emerald-400").child(if info.client_count > 0 { format!("{} Phone(s) Online", info.client_count) } else { "0 Phones Paired".into() })),
        );
    div("flex flex-col gap-4").child(sharing(p, info)).child(div("grid grid-cols-1 md:grid-cols-2 gap-4").child(qr).child(address))
}

fn history(p: &Phone) -> Node {
    let filter = p.filter.get();
    let list: Vec<Transfer> = p.transfers.with(|l| l.iter().filter(|t| filter == Filter::All || t.media() == (filter == Filter::Media)).cloned().collect());
    let pick = |f: Filter, name: &str| {
        let to = p.filter.clone();
        button("px-2.5 py-1 rounded-lg text-[11px] font-semibold transition-colors cursor-pointer")
            .class(if filter == f { "bg-white/20 text-white" } else { "text-white/50 hover:text-white" })
            .on_click(move |_| to.set(f))
            .child(name)
    };
    let line = |t: &Transfer| {
        let (glyph, tint, way) = if t.sender == "mobile" { ("ArrowDownLeft", "text-emerald-400", "From Phone") } else { ("ArrowUpRight", "text-blue-400", "Sent to Phone") };
        let open = t.file_path.as_deref().filter(|f| !f.is_empty()).map(|path| {
            div("flex items-center gap-1.5 shrink-0")
                .child(pushed("px-3 py-1.5 rounded-xl bg-white/[0.1] hover:bg-white/[0.18] text-xs font-semibold text-white transition-colors cursor-pointer").on_click(p.on_file("phone:open-file", path)).child("Open"))
                .child(
                    pushed("p-2 rounded-xl bg-white/[0.07] hover:bg-white/[0.14] text-white/70 hover:text-white transition-colors cursor-pointer")
                        .title("Reveal in Explorer")
                        .on_click(p.on_file("phone:show-in-folder", path))
                        .child(icon("ExternalLink", 13.0)),
                )
        });
        div("flex items-center justify-between p-3 rounded-2xl bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.07] transition-all")
            .key(&t.id)
            .layout()
            .initial(pose().opacity(0).y(4))
            .animate(pose().opacity(1).y(0))
            .child(
                div("flex items-center gap-3 min-w-0 pr-3").child(div("h-10 w-10 rounded-2xl bg-white/[0.08] flex items-center justify-center shrink-0").child(t.glyph())).child(
                    div("flex flex-col min-w-0").child(span("text-xs font-bold text-white truncate").title(t.name.clone()).child(&t.name)).child(
                        div("flex items-center gap-2 text-[10.5px] text-white/45 mt-0.5")
                            .child(span("").child(format_bytes(t.size)))
                            .child(span("").child("•"))
                            .child(span("inline-flex items-center gap-1 font-medium").child(icon(glyph, 11.0).class(tint)).child(span(tint).child(way)))
                            .child(span("").child("•"))
                            .child(span("").child(say(&local(t.timestamp), Fmt::Time2))),
                    ),
                ),
            )
            .child(open)
    };
    div("flex flex-col gap-3 rounded-[26px] bg-gradient-to-b from-white/[0.06] to-white/[0.02] border border-white/[0.1] p-5 backdrop-blur-2xl")
        .child(div("flex items-center justify-between gap-3").child(span("text-xs font-bold text-white/60 uppercase tracking-wider").child("All Transferred Items (").child(list.len().to_string()).child(")")).child(
            div("flex items-center gap-1 bg-white/[0.05] p-1 rounded-xl border border-white/[0.08]").child(pick(Filter::All, "All")).child(pick(Filter::Media, "Photos & Videos")).child(pick(Filter::Docs, "Documents")),
        ))
        .child(if list.is_empty() {
            div("py-12 text-center rounded-2xl bg-black/20 border border-white/[0.05] text-xs text-white/40").child("No items match this filter. Send photos, videos or documents from PC or Mobile to see them here.")
        } else {
            div("flex flex-col gap-2 max-h-80 overflow-y-auto pr-1").children(list.iter().map(line))
        })
}

pub fn phone(cx: &Cx) -> Node {
    let cx = &cx.scope("PhoneRemoteSection");
    let p = Phone::new(cx);
    let info = p.info.get();
    if p.loading.get() && info.is_none() {
        return div("flex h-72 items-center justify-center text-sm text-white/40")
            .child(div("flex flex-col items-center gap-3").child(div("h-8 w-8 rounded-full border-2 border-blue-500 border-t-transparent animate-spin")).child(span("").child("Starting Apple Continuity Bridge…")));
    }
    let info = info.unwrap_or_default();
    let (key, content) = match p.tab.get() {
        Tab::AirDrop => ("tab-airdrop", airdrop(&p)),
        Tab::Pairing => ("tab-pairing", pairing(cx, &p, &info)),
        Tab::History => ("tab-history", history(&p)),
    };
    div("flex flex-col gap-5 text-white/90 select-none")
        .child(hero(&p, &info))
        .child(tabs(&p))
        .child(presence(Leave::Wait).child(content.key(key).initial(pose().opacity(0).y(8)).animate(pose().opacity(1).y(0)).exit(pose().opacity(0).y(-8)).transition(fluid())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_the_original_writes_them() {
        assert_eq!([0.0, 512.0, 1536.0, 5_242_880.0, 1.5 * 1024f64.powi(3)].map(format_bytes), ["0 B", "512 B", "1.5 KB", "5 MB", "1.5 GB"]);
    }

    #[test]
    fn the_public_address_counts_only_while_sharing() {
        let mut i = Info { public_url: Some("https://x".into()), ..Default::default() };
        assert_eq!(i.public(), None);
        i.global_sharing = Some(true);
        assert_eq!(i.public(), Some("https://x"));
    }
}
