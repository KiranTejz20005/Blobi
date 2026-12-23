"""Print markdown tables from results/runs.jsonl: median [min-max] per candidate.

Memory uses every run: private bytes do not depend on load, but Windows can trim
working sets when other jobs need memory, so read those two together. CPU, pacing, startup and latency use only runs whose own phase
was uncontended when there are any; otherwise all runs, marked with *.
A cell without a run says "not measured".
"""
import json
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent / "results" / "runs.jsonl"
runs = defaultdict(lambda: defaultdict(list))
order = []
for line in path.read_text(encoding="utf8").splitlines():
    r = json.loads(line)
    if r["name"] not in order:
        order.append(r["name"])
    runs[r["name"]][r["kind"]].append(r)


def cell(values, digits=1):
    v = [x for x in values if x is not None]
    if not v:
        return "not measured"
    if len(v) == 1:
        return f"{v[0]:.{digits}f} (n=1)"
    return f"{st.median(v):.{digits}f} [{min(v):.{digits}f}-{max(v):.{digits}f}]"


def table(title, head, rows):
    print(f"\n### {title}\n\n| " + " | ".join(head) + " |\n|" + "---|" * len(head))
    for r in rows:
        print("| " + " | ".join(r) + " |")


def phase(rs, p, k):
    return [r["phases"].get(p, {}).get(k) for r in rs]


def main(name):
    """Runs with the full closed / animating / open / closed timeline."""
    return runs[name]["main"] + runs[name]["mem"]


BUSY = 300  # background load limit, percent of one core; same as run-all.ps1


def has_cpu(r, p):
    return p == "x" or r["phases"][p].get("cpuPct") is not None


def pick(name, p, *kinds):
    """(runs, clean): runs of these kinds that have phase p, only the ones where
    that phase itself was uncontended if there are any."""
    rs = [r for k in kinds for r in runs[name][k] if p in r["phases"] and has_cpu(r, p)]
    ok = [r for r in rs if not r["phases"][p]["contended"] and (r["phases"][p].get("restOfSystemCpuPct") or 0) <= BUSY]
    return (ok, True) if ok else (rs, False)


def cpu(name, p, *kinds):
    rs, clean = pick(name, p, *kinds)
    if not rs:
        return "not measured"
    loads = phase(rs, p, "restOfSystemCpuPct")
    return f"{cell(phase(rs, p, 'cpuPct'), 2)}{'' if clean else ' *'}; load {min(loads):.0f}-{max(loads):.0f}"


ORDER = ["d2d-hw", "d2d-hw-hybrid", "d2d-warp", "d2d-warp-hybrid", "d2d-soft", "d2d-hw-slim", "tinyskia",
         "slint-sw-ulw", "slint-winit-sw", "wgpu-dx12", "egui-glow", "slint-winit-gl"]
order.sort(key=lambda n: ORDER.index(n) if n in ORDER else 99)
names = [n for n in order if main(n)]
for p, title in [
    ("idle", "Idle closed, 15 s after a fresh start"),
    ("anim", "During continuous open/close animation"),
    ("open", "Open, static"),
    ("idleAfterUse", "Closed again, about 16 s after use"),
]:
    table(
        f"Memory: {title} (MB)",
        ["Candidate", "Working set", "Private working set", "Private bytes", "Peak working set", "Threads", "Runs"],
        [
            [n]
            + [cell(phase(main(n), p, k)) for k in ("wsMB", "privateWsMB", "privateBytesMB", "peakWsMB")]
            + [cell(phase(main(n), p, "threads"), 0), str(len(main(n)))]
            for n in names
        ],
    )

table(
    "CPU, percent of one core; then the background load it was measured under, same unit",
    ["Candidate", "Idle closed, 30 s", "Animating, 10 s", "Open static, 4 s", "Closed again, 4 s"],
    [
        [n, cpu(n, "idle", "main", "idle"), cpu(n, "anim", "main", "pace"), cpu(n, "open", "main"), cpu(n, "idleAfterUse", "main")]
        for n in names
    ],
)
rows, work, start = [], [], []
for n in names:
    # One row per compositor rate: a sleeping monitor makes DWM run slower.
    # Runs without a recorded rate are left out.
    by_rate = defaultdict(list)
    for r in pick(n, "anim", "main", "pace", "gpu")[0]:
        if r.get("dwmHz") and r["kind"] != "gpu":
            by_rate["165 Hz" if r["dwmHz"] > 120 else "60 Hz"].append(r)
    clean = pick(n, "anim", "main", "pace")[1]
    star = "" if clean else " *"
    for rate, rs in sorted(by_rate.items(), reverse=True):
        rows.append(
            [n + star, rate, str(len(rs)), cell(phase(rs, "anim", "restOfSystemCpuPct"), 0)]
            + [cell([r["stats"][k] for r in rs], d) for k, d in
               (("fps", 1), ("p50", 2), ("p95", 2), ("p99", 2), ("max", 1), ("late_pct", 2))]
        )
    # UpdateLayeredWindow is CPU work, so it counts. Present on a swapchain is
    # not: it blocks for vsync, so those candidates report drawing only.
    rs = pick(n, "anim", "main", "pace")[0]
    ulw = n in ("d2d-soft", "tinyskia", "slint-sw-ulw")
    if ulw:
        rs = [r for r in rs if r["stats"].get("work_frames")]
    keys = ("work_p50", "work_p99") if ulw else ("render_p50", "render_p99")
    if n in ("wgpu-dx12", "slint-winit-sw"):  # their hooks include a vsync wait or miss the drawing
        rs = []
    work.append([n + star, "draw + UpdateLayeredWindow" if ulw else "draw calls only"] + [cell([r["stats"][k] for r in rs], 2) for k in keys])
    rs, clean = pick(n, "idle", "main", "pace", "idle")
    start.append([n + ("" if clean else " *"), cell([r["stats"]["first_frame_ms"] for r in rs], 0), f"{main(n)[-1]['exeMB']:.2f}"])
table(
    "Frame pacing while animating, ms",
    ["Candidate", "DWM rate", "Runs", "Background load, %", "fps", "p50", "p95", "p99", "max", "Later than 1.5 refreshes, %"],
    rows,
)
table(
    "CPU-side work per animated frame, ms (the budget at 165 Hz is 6.06)",
    ["Candidate", "What is timed", "p50", "p99"],
    work,
)
table("Startup and size", ["Candidate", "Process start to first frame, ms", "Exe, MB"], start)

rows = []
for n in order:
    # All runs: open latency was wanted whatever the load. * = some contended.
    rs = runs[n]["latency"]
    clean = not any(r["contended"] for r in rs)
    if not rs:
        continue
    opens = [[o["first_present_ms"] for o in r["stats"]["opens"]] for r in rs]
    note = lambda k: [x["v"] for r in rs for x in r["stats"]["notes"] if x["k"] == k]
    rows.append([
        n + ("" if clean else " *"),
        str(len(rs)),
        cell([o[0] for o in opens if o]),
        cell([x for o in opens for x in o[1:]]),
        cell(note("create_ms")),
        cell(note("release_ms")),
    ])
table(
    "Open latency from rest: trigger to the first grown frame, ms",
    ["Candidate", "Runs", "First open", "Later opens", "Device creation", "Device release"],
    rows,
)

rows = []
for n in order:
    rs = runs[n]["gpu"]
    if rs:
        rows.append([n] + [cell(phase(rs, p, k)) for p, k in (
            ("idle", "gpu_3d_pct"), ("anim", "gpu_3d_pct"), ("anim", "gpu_copy_pct"),
            ("idle", "gpuDedicatedMB"), ("anim", "gpuDedicatedMB"), ("idleAfterUse", "gpuDedicatedMB"))])
if rows:
  table(
    "GPU counters for the process (separate run)",
    ["Candidate", "3D idle, %", "3D animating, %", "Copy animating, %", "VRAM idle, MB", "VRAM animating, MB", "VRAM closed again, MB"],
    rows,
)
