//! What an agent writes, set as text: headings, bold, italics, code, lists, quotes and links
//! (`ui/MarkdownText.tsx`).
use crate::data::flow::copy_text;
use blobi_ui::ui::*;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
enum Block {
    Heading(usize, String),
    Code { language: String, text: String },
    List(Vec<String>),
    Ordered(Vec<String>),
    Quote(String),
    Paragraph(String),
    Divider,
}

#[derive(Clone, Debug, PartialEq)]
enum Inline<'a> {
    Text(&'a str),
    Code(&'a str),
    Bold(&'a str),
    Italic(&'a str),
    Link(&'a str),
}

/// Without the tags agents wrap prompts in, and the marks left where text was cut.
fn clean(s: &str) -> String {
    const OPEN: &str = "<USER_REQUEST>";
    const CLOSE: &str = "</USER_REQUEST>";
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once(OPEN) {
        let Some((inside, next)) = after.split_once(CLOSE) else { break };
        out.push_str(before);
        out.push_str(inside);
        rest = next;
    }
    out.push_str(rest);
    let mut cut = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(at) = rest.find('<') {
        let end = truncated(&rest[at..]);
        cut.push_str(&rest[..at + if end == 0 { 1 } else { 0 }]);
        rest = &rest[at + end.max(1)..];
    }
    cut.push_str(rest);
    cut.trim().to_string()
}

/// How long the `<truncated 123 bytes>` is that `s` starts with; 0 when it does not.
fn truncated(s: &str) -> usize {
    let word = |s: &str, w: &str| s.get(..w.len()).filter(|p| p.eq_ignore_ascii_case(w)).map(|_| w.len());
    let some = |s: &str, f: fn(char) -> bool| Some(s.len() - s.trim_start_matches(f).len()).filter(|n| *n > 0);
    let found = || {
        let mut n = word(s, "<truncated")?;
        n += some(&s[n..], char::is_whitespace)?;
        n += some(&s[n..], |c| c.is_ascii_digit())?;
        n += some(&s[n..], char::is_whitespace)?;
        Some(n + word(&s[n..], "bytes>")?)
    };
    found().unwrap_or(0)
}

/// `## Title`: how deep, and the title.
fn heading(line: &str) -> Option<(usize, &str)> {
    let title = line.trim_start_matches('#');
    let level = line.len() - title.len();
    ((1..=6).contains(&level) && title.starts_with(char::is_whitespace) && title.chars().count() > 1).then(|| (level, title.trim()))
}
fn bullet(line: &str) -> Option<&str> {
    line.trim_start().strip_prefix(['-', '*']).filter(|r| r.starts_with(char::is_whitespace)).map(str::trim)
}
fn numbered(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == line.len() {
        return None;
    }
    rest.strip_prefix('.').filter(|r| r.starts_with(char::is_whitespace)).map(str::trim)
}
fn rule(line: &str) -> bool {
    matches!(line.trim(), "---" | "___" | "***")
}
fn fence(line: &str) -> Option<&str> {
    line.trim().strip_prefix("```")
}
fn quoted(line: &str) -> Option<&str> {
    line.strip_prefix('>').map(|r| r.strip_prefix(char::is_whitespace).unwrap_or(r))
}

fn blocks(source: &str) -> Vec<Block> {
    let mut lines = source.lines().peekable();
    let mut out = Vec::new();
    while let Some(line) = lines.next() {
        // The lines that follow for as long as they are of the same kind.
        fn more<'a>(first: &str, lines: &mut std::iter::Peekable<std::str::Lines<'a>>, is: fn(&str) -> Option<&str>) -> Vec<String> {
            let mut all = vec![first.to_string()];
            while let Some(next) = lines.peek().and_then(|l| is(l)) {
                all.push(next.to_string());
                lines.next();
            }
            all
        }
        if line.trim().is_empty() {
            continue;
        }
        if rule(line) {
            out.push(Block::Divider);
        } else if let Some(language) = fence(line) {
            let code: Vec<&str> = lines.by_ref().take_while(|l| fence(l).is_none()).collect();
            out.push(Block::Code { language: language.trim().into(), text: code.join("\n") });
        } else if let Some((level, title)) = heading(line) {
            out.push(Block::Heading(level, title.into()));
        } else if let Some(first) = quoted(line) {
            out.push(Block::Quote(more(first, &mut lines, quoted).join("\n")));
        } else if let Some(first) = bullet(line) {
            out.push(Block::List(more(first, &mut lines, bullet)));
        } else if let Some(first) = numbered(line) {
            out.push(Block::Ordered(more(first, &mut lines, numbered)));
        } else {
            let ends = |l: &str| l.trim().is_empty() || fence(l).is_some() || l.starts_with(['#', '>']) || bullet(l).is_some() || numbered(l).is_some() || rule(l);
            let mut all = vec![line];
            while let Some(next) = lines.next_if(|l| !ends(l)) {
                all.push(next);
            }
            out.push(Block::Paragraph(all.join(" ")));
        }
    }
    out
}

/// The marked stretch that `s` starts with, and how long it is with its marks.
fn mark(s: &str) -> Option<(Inline<'_>, usize)> {
    let between = |mark: &str, end: char| {
        let inside = s.strip_prefix(mark)?;
        let n = inside.find(end).filter(|n| *n > 0)?;
        inside[n..].starts_with(mark).then(|| (&inside[..n], n + 2 * mark.len()))
    };
    if let Some((t, n)) = between("`", '`') {
        return Some((Inline::Code(t), n));
    }
    if let Some((t, n)) = between("**", '*') {
        return Some((Inline::Bold(t), n));
    }
    if let Some((t, n)) = between("*", '*') {
        return Some((Inline::Italic(t), n));
    }
    let inside = s.strip_prefix('[')?;
    let n = inside.find(']').filter(|n| *n > 0)?;
    let url = inside[n + 1..].strip_prefix('(')?;
    let m = url.find(')').filter(|m| *m > 0)?;
    Some((Inline::Link(&inside[..n]), n + m + 4))
}

fn inlines(s: &str) -> Vec<Inline<'_>> {
    let (mut out, mut from, mut at) = (Vec::new(), 0, 0);
    while let Some(n) = s[at..].find(['`', '*', '[']) {
        at += n;
        match mark(&s[at..]) {
            Some((piece, len)) => {
                if at > from {
                    out.push(Inline::Text(&s[from..at]));
                }
                out.push(piece);
                at += len;
                from = at;
            }
            None => at += 1,
        }
    }
    if from < s.len() {
        out.push(Inline::Text(&s[from..]));
    }
    out
}

fn inline(s: &str) -> Vec<Node> {
    inlines(s)
        .into_iter()
        .map(|i| match i {
            Inline::Text(t) => text(t),
            Inline::Code(t) => code("rounded-[4px] border border-white/[0.08] bg-white/[0.08] px-1 py-0.5 font-mono text-[11px] text-[#64D2FF]").child(t),
            Inline::Bold(t) => strong("font-semibold text-white").child(t),
            Inline::Italic(t) => em("italic text-white/85").child(t),
            Inline::Link(t) => span("text-[#0A84FF] underline underline-offset-2").child(t),
        })
        .collect()
}

pub fn markdown(cx: &Cx, content: &str, class: &str) -> Node {
    let cx = &cx.scope("MarkdownText");
    let blocks = cx.memo(content.to_string(), |c| Rc::new(blocks(&clean(c))));
    div(format!("space-y-2 text-[12.5px] leading-relaxed text-white/90 break-words {class}")).children(blocks.iter().enumerate().map(|(i, b)| {
        match b {
            Block::Heading(1, t) => h1("mt-3.5 mb-1.5 text-[15px] font-bold text-white tracking-tight").child(inline(t)),
            Block::Heading(2, t) => h2("mt-3 mb-1 text-[13.5px] font-semibold text-white tracking-tight").child(inline(t)),
            Block::Heading(_, t) => h3("mt-2 mb-0.5 text-[12.5px] font-semibold text-white/95").child(inline(t)),
            Block::Divider => div("my-2 border-t border-white/[0.08]"),
            Block::Quote(t) => div("my-1.5 border-l-2 border-[#0A84FF] bg-white/[0.03] py-1 pl-2.5 pr-2 rounded-r-md text-[12px] italic text-white/70").child(inline(t)),
            Block::List(items) => {
                ul("my-1 space-y-1 pl-1").children(items.iter().map(|item| li("flex items-start gap-2").child(span("mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-white/40")).child(span("flex-1").child(inline(item)))))
            }
            Block::Ordered(items) => ul("my-1 space-y-1 pl-1").children(items.iter().enumerate().map(|(n, item)| {
                li("flex items-start gap-1.5").child(span("shrink-0 font-mono text-[11px] font-medium text-white/45 w-4 text-right").child((n + 1).to_string()).child(".")).child(span("flex-1").child(inline(item)))
            })),
            Block::Code { language, text } => code_block(&cx.scope(format!("code {i}")), language, text),
            Block::Paragraph(t) => p("leading-relaxed").child(inline(t)),
        }
        .key(i)
    }))
}

fn code_block(cx: &Cx, language: &str, source: &str) -> Node {
    let copied = cx.state(|| false);
    let (app, set, all) = (cx.app(), copied.clone(), source.to_string());
    let copy = move |_: &mut Ev| {
        copy_text(&app, &all);
        set.set(true);
        let set = set.clone();
        app.after(1.6, move || set.set(false));
    };
    div("my-2 overflow-hidden rounded-[10px] border border-white/[0.08] bg-black/60 shadow-sm")
        .child(
            div("flex items-center justify-between border-b border-white/[0.06] bg-white/[0.03] px-3 py-1 text-[10.5px] font-medium text-white/50")
                .child(span("font-mono").child(if language.is_empty() { "text" } else { language }))
                .child(button("flex items-center gap-1 hover:text-white transition-colors").on_click(copy).child(if copied.get() {
                    group().child(icon("Check", 11.0).class("text-[#34C759]")).child(span("text-[#34C759]").child("Copied"))
                } else {
                    group().child(icon("Copy", 11.0)).child(span("").child("Copy"))
                })),
        )
        .child(pre("p-2.5 font-mono text-[11px] leading-relaxed text-white/85 overflow-x-auto whitespace-pre [scrollbar-width:none]").child(code("").child(source)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_falls_into_blocks() {
        let s = "# Plan\r\ntwo lines\nof text\n---\n- one\n * two\n1. first\n12. second\n> said\n>twice\n```rust\nlet a = 1;\n\n  b\n```\n#not a heading\n######## nor this\n";
        assert_eq!(
            blocks(s),
            [
                Block::Heading(1, "Plan".into()),
                Block::Paragraph("two lines of text".into()),
                Block::Divider,
                Block::List(vec!["one".into(), "two".into()]),
                Block::Ordered(vec!["first".into(), "second".into()]),
                Block::Quote("said\ntwice".into()),
                Block::Code { language: "rust".into(), text: "let a = 1;\n\n  b".into() },
                Block::Paragraph("#not a heading".into()),
                Block::Paragraph("######## nor this".into()),
            ]
        );
        assert_eq!(blocks("```\nnever closed"), [Block::Code { language: "".into(), text: "never closed".into() }]);
    }

    #[test]
    fn marks_within_a_line() {
        use Inline::*;
        assert_eq!(inlines("Set `a*b` to **two**, *not* [this](u)."), [Text("Set "), Code("a*b"), Text(" to "), Bold("two"), Text(", "), Italic("not"), Text(" "), Link("this"), Text(".")]);
        assert_eq!(inlines("2 * 3 and [x] é`"), [Text("2 * 3 and [x] é`")]);
        assert_eq!(inlines("**a*b"), [Text("*"), Italic("a"), Text("b")]);
    }

    #[test]
    fn leftovers_of_the_prompt_are_taken_out() {
        assert_eq!(clean(" <USER_REQUEST>Fix it</USER_REQUEST> now <truncated 1200 bytes>"), "Fix it now");
        assert_eq!(clean("a < b <TRUNCATED  3 bytes>c <truncated bytes>"), "a < b c <truncated bytes>");
        assert_eq!(clean("<USER_REQUEST>open"), "<USER_REQUEST>open");
    }
}
