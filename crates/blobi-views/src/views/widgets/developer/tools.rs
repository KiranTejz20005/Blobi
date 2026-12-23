//! Cursor, the Downloads folder and the clipboard.
use super::{empty, folder_name, list, row_spring, WidgetData};
use crate::data::{poll, read};
use crate::kit::js::{fixed, num, round};
use crate::kit::widgets::MEDIUM;
use crate::kit::{tile, title};
use blobi_ui::ui::*;
use serde::Deserialize;
use serde_json::json;

fn row(class: &str) -> Node {
    button(format!("flex shrink-0 items-center gap-2 rounded-[9px] bg-white/[0.07] px-2.5 py-[6px] text-left transition-colors hover:bg-white/[0.13] {class}"))
}

/// Whether Cursor is installed, the folders it opened lately, and a button to open another.
pub fn cursor(cx: &Cx, _: &WidgetData) -> Node {
    #[derive(Clone, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Status {
        installed: bool,
        recent: Vec<String>,
    }
    let cx = &cx.scope("CursorWidget");
    let status = poll::<Status>(cx, "cursor:status", None).get();
    let open = |folder: Option<&String>| {
        let (app, args) = (cx.app(), folder.map(|f| json!(f)).into_iter().collect::<Vec<_>>());
        move |_: &mut Ev| app.invoke("cursor:open", args.clone())
    };
    let more = status.as_ref().is_some_and(|s| s.installed).then(|| {
        button("flex h-[22px] items-center gap-1 rounded-full bg-white/[0.1] px-2.5 text-[11px] font-medium text-white transition-transform active:scale-95")
            .on_click(open(None))
            .child(icon_stroke("FolderOpen", 11.0, 2.4))
            .child("Open folder")
    });
    let body = status.map(|s| {
        if !s.installed {
            empty("Cursor isn’t installed.")
        } else if s.recent.is_empty() {
            empty("No recent folders.")
        } else {
            list("gap-1").children(s.recent.iter().map(|folder| {
                row("")
                    .key(folder)
                    .title(folder.clone())
                    .on_click(open(Some(folder)))
                    .child(span("min-w-0 flex-1 truncate text-[12.5px] leading-none text-white").child(folder_name(folder)))
                    .child(span("shrink-0 text-[10.5px] text-white/45").child("Open"))
            }))
        }
    });
    tile(MEDIUM).view(cx, div("flex h-full flex-col").child(div("flex items-center justify-between").child(title("var(--color-ios-teal)", "Cursor")).child(more)).child(body))
}

/// "1.3 GB", "84 MB", "212 KB": never less than one.
fn file_size(bytes: f64) -> String {
    if bytes >= 1e9 {
        format!("{} GB", fixed(bytes / 1e9, 1))
    } else if bytes >= 1e6 {
        format!("{} MB", num(round(bytes / 1e6)))
    } else {
        format!("{} KB", num(round(bytes / 1e3).max(1.0)))
    }
}

/// The newest files in Downloads; a browser's unfinished ones are marked. Click to show in the folder.
pub fn downloads(cx: &Cx, _: &WidgetData) -> Node {
    #[derive(Clone, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Download {
        name: String,
        path: String,
        size: f64,
        /// Still arriving.
        active: bool,
    }
    let cx = &cx.scope("DownloadsWidget");
    let files = poll::<Vec<Download>>(cx, "downloads:get", Some(3.0)).get().unwrap_or_default();
    let active = files.iter().filter(|f| f.active).count();
    let body = if files.is_empty() {
        nothing_yet("Download", "No downloads yet.", "text-[12px] text-white/60")
    } else {
        list("gap-1").children(files.iter().map(|f| {
            let (app, path) = (cx.app(), f.path.clone());
            row("")
                .key(&f.path)
                .title("Show in folder")
                .on_click(move |_| app.invoke("downloads:reveal", vec![json!(path)]))
                .child(span("min-w-0 flex-1 truncate text-[12px] leading-none text-white").child(&f.name))
                .child(span(format!("shrink-0 text-[10.5px] {}", if f.active { "text-ios-blue" } else { "text-white/45" })).child(if f.active { "Downloading".into() } else { file_size(f.size) }))
        }))
    };
    tile(MEDIUM).view(
        cx,
        div("flex h-full flex-col")
            .child(
                div("flex items-baseline justify-between")
                    .child(title("var(--color-ios-green)", "Downloads"))
                    .child((active > 0).then(|| span("text-[11px] font-semibold leading-none text-ios-blue").child(active.to_string()).child(" downloading"))),
            )
            .child(body),
    )
}

/// A picture and a line where a list will be.
fn nothing_yet(name: &str, what: &str, class: &'static str) -> Node {
    div("my-auto flex flex-col items-center gap-1.5 text-center").child(icon_stroke(name, 20.0, 1.8).class("text-white/45")).child(span(class).child(what))
}

/// What was copied lately. Click to copy it again.
pub fn clipboard(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("ClipboardWidget");
    let items = cx.state(Vec::<String>::new);
    let copied = cx.state(|| None::<usize>);
    let tick = cx.state(|| None::<Timeout>);
    let refresh = {
        let (app, items) = (cx.app(), items.clone());
        move || {
            let items = items.clone();
            app.ask("clipboard:get", Vec::new(), move |v| {
                if let Some(v) = read(&v) {
                    items.set(v);
                }
            });
        }
    };
    cx.effect((), {
        let (refresh, tick) = (refresh.clone(), tick.clone());
        move || {
            refresh();
            move || {
                if let Some(t) = tick.quiet(Option::take) {
                    t.cancel();
                }
            }
        }
    });
    // The app says when anything is copied, so there is no need to keep asking as the web app did.
    cx.on("clipboard:updated", {
        let refresh = refresh.clone();
        move |_| refresh()
    });
    let copy = {
        let (app, copied, refresh) = (cx.app(), copied.clone(), refresh.clone());
        move |index: usize| {
            let refresh = refresh.clone();
            app.ask("clipboard:copy", vec![json!(index)], move |_| refresh());
            copied.set(Some(index));
            let done = copied.clone();
            if let Some(before) = tick.quiet(|t| t.replace(app.after(0.9, move || done.set(None)))) {
                before.cancel();
            }
        }
    };
    let (list_, done) = (items.get(), copied.get());
    let clear = (!list_.is_empty()).then(|| {
        let app = cx.app();
        button("grid h-[20px] w-[20px] place-items-center rounded-full text-white/50 transition-colors hover:bg-white/10 hover:text-white")
            .label("Clear clipboard history")
            .on_click(move |_| {
                let refresh = refresh.clone();
                app.ask("clipboard:clear", Vec::new(), move |_| refresh());
            })
            .child(icon_stroke("Trash2", 12.0, 2.2))
    });
    let body = if list_.is_empty() {
        nothing_yet("ClipboardList", "Nothing copied yet.", "text-[12px] leading-snug text-white/60")
    } else {
        list("gap-1").child(presence(Leave::Sync).skip_first().children(list_.iter().enumerate().map(|(i, text)| {
            let copy = copy.clone();
            row("")
                .key(format!("{i}:{}", text.chars().take(48).collect::<String>()))
                .layout_position()
                .on_click(move |_| copy(i))
                .initial(pose().opacity(0).y(-6))
                .animate(pose().opacity(1).y(0))
                .exit(pose().opacity(0))
                .transition(row_spring())
                .child(span("min-w-0 flex-1 truncate text-[12px] leading-none text-white text-pretty").child(one_line(text)))
                .child((done == Some(i)).then(|| icon_stroke("Check", 12.0, 3.0).class("shrink-0 text-ios-green")))
        })))
    };
    tile(MEDIUM).view(cx, div("flex h-full flex-col").child(div("flex items-center justify-between").child(title("var(--color-ios-orange)", "Clipboard")).child(clear)).child(body))
}

/// Every run of white space as one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_short() {
        assert_eq!([84e6, 212e3, 1.3e9, 10.0, 999_600_000.0].map(file_size), ["84 MB", "212 KB", "1.3 GB", "1 KB", "1000 MB"]);
    }

    #[test]
    fn copied_text_fits_a_line() {
        assert_eq!(one_line("  fn main() {\r\n\tlet a;\n}\n"), "fn main() { let a; }");
    }
}
