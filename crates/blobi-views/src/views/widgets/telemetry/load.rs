//! CPU over the last minute, Activity Monitor style, with memory and GPU beside or beneath. The app
//! keeps the minute, so the CPU graph is not empty on opening.
use super::WidgetData;
use crate::data::poll_each;
use crate::data::system::Usage;
use crate::kit::widgets::{span as units, SizeKey, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;

const POINTS: usize = 30;
const CPU: &str = "var(--color-ios-green)";
const MEMORY: &str = "var(--color-ios-blue)";
const GPU: &str = "var(--color-ios-purple)";

/// A filled line over the last readings (0 to 1), oldest first, the newest at the right edge.
fn spark(values: &[f64], width: f64, height: f64, color: &str, class: &str) -> Node {
    let n = values.len();
    let points: Vec<(f64, f64)> = values.iter().enumerate().map(|(i, v)| (width - (n - 1 - i) as f64 * width / (POINTS - 1) as f64, height - v.clamp(0.0, 1.0) * (height - 2.0) - 1.0)).collect();
    let line = points.iter().map(|(x, y)| format!("{x},{y}")).collect::<Vec<_>>().join(" ");
    let drawn = (n > 1).then(|| {
        vec![
            shape::polygon().attr("points", format!("{},{height} {line} {width},{height}", points[0].0)).attr("fill", color).attr("fill-opacity", 0.22),
            shape::polyline().attr("points", &line).attr("fill", "none").attr("stroke", color).attr("stroke-width", 1.5).attr("stroke-linejoin", "round").attr("vector-effect", "non-scaling-stroke"),
        ]
    });
    svg(class.to_string()).view(0.0, 0.0, width as f32, height as f32).attr("preserveAspectRatio", "none").css(format!("width:100%;height:{height}px")).child(drawn)
}

/// The last reading, and the trail of those the app keeps no history of.
#[derive(Clone, Default)]
struct Load {
    now: Option<Usage>,
    memory: Vec<f64>,
    gpu: Vec<f64>,
}
impl Load {
    fn take(&mut self, u: Usage) {
        // A steady reading is still a new point on the line.
        for (trail, value) in [(&mut self.memory, Some(u.memory)), (&mut self.gpu, u.gpu.map(|g| g / 100.0))] {
            trail.extend(value);
            trail.drain(..trail.len().saturating_sub(POINTS));
        }
        self.now = Some(u);
    }
}

fn percent(share: Option<f64>) -> String {
    share.map_or("—".into(), |s| format!("{}%", js::round(s * 100.0)))
}

fn uptime_label(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    let (days, hours, minutes) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

pub fn system(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("SystemWidget");
    let size = widget_size(cx, SizeKey::S);
    let load = cx.state(Load::default);
    poll_each(cx, "usage:get", Some(2.0), {
        let load = load.clone();
        move |u| load.update(|l| l.take(u))
    });
    let uptime = cx.state(|| None::<f64>);
    cx.effect(size == SizeKey::L, {
        let (uptime, app) = (uptime.clone(), cx.app());
        move || {
            if size == SizeKey::L {
                app.ask("system:stats", Vec::new(), move |v| uptime.set(v["uptimeSeconds"].as_f64()));
            }
        }
    });
    let Load { now, memory: memory_trail, gpu: gpu_trail } = load.get();
    let (cpu, memory, gpu) = (now.as_ref().map(|u| u.cpu), now.as_ref().map(|u| u.memory), now.as_ref().and_then(|u| u.gpu).map(|g| g / 100.0));
    let history = now.map(|u| u.cpu_history).unwrap_or_default();
    let head = |label: &'static str, share, color: &str, class: &str| div("flex items-baseline justify-between").child(title(color, label)).child(rolling(&cx.scope(label), &percent(share), class, ""));

    if size == SizeKey::L {
        let panel = |label, share, values: &[f64], color: &str| div("min-h-0 flex-1").child(head(label, share, color, "t-headline")).child(spark(values, 254.0, 46.0, color, "mt-1"));
        return tile(MEDIUM).height(units(4)).view(
            cx,
            div("flex h-full flex-col gap-1.5")
                .child(panel("CPU", cpu, &history, CPU))
                .child(panel("Memory", memory, &memory_trail, MEMORY))
                .child(panel("GPU", gpu, &gpu_trail, GPU))
                .child(uptime.get().map(|s| span("t-caption leading-none").child("Up ").child(uptime_label(s)))),
        );
    }

    if size == SizeKey::M {
        return tile(MEDIUM).view(
            cx,
            div("flex h-full gap-4").child(div("flex min-w-0 flex-1 flex-col").child(head("CPU", cpu, CPU, "t-headline")).child(spark(&history, 140.0, 60.0, CPU, "my-auto"))).child(
                div("flex shrink-0 items-center gap-3").children([("Memory", memory, MEMORY), ("GPU", gpu, GPU)].map(|(label, share, color)| {
                    div("flex flex-col items-center gap-1.5")
                        .key(label)
                        .child(ring(Ring { size: 46.0, share: share.unwrap_or(0.0) as f32, color: color.into(), stroke: None }, span("text-[11px] font-semibold leading-none text-white").child(percent(share))))
                        .child(span("t-caption leading-none").child(label))
                })),
            ),
        );
    }

    let figure = |label: &str, share| span("text-white/60").child(label).child(" ").child(span("font-medium text-white").child(percent(share)));
    tile(TILE).view(
        cx,
        div("flex h-full flex-col")
            .child(head("CPU", cpu, CPU, "text-[20px] font-semibold leading-none tracking-[-0.02em] text-white"))
            .child(spark(&history, 108.0, 30.0, CPU, "my-auto"))
            .child(div("flex justify-between text-[11px] leading-none").child(figure("Memory", memory)).child(figure("GPU", gpu))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trail_keeps_the_last_thirty() {
        let mut l = Load::default();
        for i in 0..40 {
            l.take(Usage { memory: i as f64, gpu: (i % 2 == 0).then_some(50.0), ..Default::default() });
        }
        assert_eq!((l.memory.len(), l.memory[0], l.gpu.len()), (30, 10.0, 20));
    }

    #[test]
    fn uptime_drops_what_is_too_small() {
        assert_eq!([187_400.0, 7_260.0, 59.0].map(uptime_label), ["2d 4h", "2h 1m", "0m"]);
    }
}
