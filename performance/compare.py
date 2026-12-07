#!/usr/bin/env python3
"""Compare two exact binaries on a single offline Linux runner."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import select
import statistics
import subprocess
import tempfile
import time

HZ = os.sysconf("SC_CLK_TCK")

def stat(pid):
    # comm can contain spaces or parentheses; fields after its last ')' are fixed.
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(fields[1]), int(fields[11]) + int(fields[12])

def memory(pid):
    out = {}
    for line in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
        key, sep, value = line.partition(":")
        if sep and key in ("Rss", "Pss", "Private_Clean", "Private_Dirty"):
            out[key] = int(value.split()[0]) * 1024
    return out

def snapshot(root):
    parents = {}
    for proc in Path("/proc").iterdir():
        if proc.name.isdigit():
            try:
                pid = int(proc.name)
                parents[pid] = stat(pid)
            except (OSError, ValueError, IndexError):
                pass
    if root not in parents:
        raise RuntimeError("application disappeared")
    pids = {root}
    while True:
        extra = {pid for pid, (parent, _) in parents.items() if parent in pids}
        if extra <= pids:
            break
        pids |= extra
    totals = {"rss_bytes": 0, "pss_bytes": 0, "uss_bytes": 0}
    measured = 0
    for pid in pids:
        try:
            m = memory(pid)
        except (OSError, ValueError):
            if pid == root:
                raise
            continue
        totals["rss_bytes"] += m["Rss"]
        totals["pss_bytes"] += m["Pss"]
        totals["uss_bytes"] += m["Private_Clean"] + m["Private_Dirty"]
        measured += 1
    return {**totals, "processes": measured, "root_cpu_ticks": parents[root][1]}

def run_trial(exe, seconds, label, trial, evidence):
    with tempfile.TemporaryDirectory(prefix="disrust-perf-") as tmp:
        home = Path(tmp)
        runtime = home / "runtime"
        runtime.mkdir(mode=0o700)
        # No inherited session bus, proxy credentials, application settings or secrets.
        env = {
            "PATH": "/usr/bin:/bin", "HOME": str(home), "XDG_CONFIG_HOME": str(home / "config"),
            "XDG_CACHE_HOME": str(home / "cache"), "XDG_DATA_HOME": str(home / "data"),
            "XDG_RUNTIME_DIR": str(runtime), "LANG": "C.UTF-8",
            "LIBGL_ALWAYS_SOFTWARE": "1", "RUSTCORD_KEEP_OTHERS": "1",
        }
        app = None
        r, w = os.pipe()
        with (evidence / f"{label}-{trial}.log").open("wb") as log:
            xvfb = subprocess.Popen(
                ["Xvfb", "-displayfd", str(w), "-screen", "0", "1280x800x24", "-nolisten", "tcp"],
                pass_fds=(w,), env=env, stdout=log, stderr=log)
            os.close(w)
            try:
                if not select.select([r], [], [], 10)[0]:
                    raise RuntimeError("Xvfb startup timeout")
                display = os.read(r, 64).decode().strip()
                if not display.isdigit():
                    raise RuntimeError("invalid Xvfb display")
                env["DISPLAY"] = ":" + display
                started = time.monotonic()
                app = subprocess.Popen([str(exe), "--demo"], cwd=home, env=env, stdout=log, stderr=log)
                samples = []
                first_window = None
                for target in range(1, seconds + 1):
                    time.sleep(max(0, started + target - time.monotonic()))
                    if app.poll() is not None:
                        raise RuntimeError(f"{label} exited early ({app.returncode})")
                    if first_window is None:
                        # xdotool detects a visible window, not a fully painted frame.
                        probe = subprocess.run(
                            ["xdotool", "search", "--onlyvisible", "--pid", str(app.pid)],
                            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=2)
                        if probe.returncode == 0:
                            first_window = time.monotonic() - started
                    if target % 5 == 0 or target == seconds:
                        snap = snapshot(app.pid)
                        snap["elapsed_seconds"] = time.monotonic() - started
                        samples.append(snap)
                if first_window is None:
                    raise RuntimeError("no visible demo window detected")
                settled = [s for s in samples if s["elapsed_seconds"] >= 15]
                first, last = settled[0], settled[-1]
                cpu = (last["root_cpu_ticks"] - first["root_cpu_ticks"]) / HZ
                windows = []
                for a, b in zip(samples, samples[1:]):
                    windows.append({
                        "from_seconds": round(a["elapsed_seconds"]),
                        "to_seconds": round(b["elapsed_seconds"]),
                        "root_cpu_percent_one_core": 100 * (b["root_cpu_ticks"] - a["root_cpu_ticks"]) / HZ / (b["elapsed_seconds"] - a["elapsed_seconds"]),
                    })
                late = [s for s in samples if s["elapsed_seconds"] >= 30]
                late_cpu = (late[-1]["root_cpu_ticks"] - late[0]["root_cpu_ticks"]) / HZ
                return {
                    "label": label, "trial": trial, "first_visible_window_seconds": first_window,
                    "settled_pss_bytes": int(statistics.median(s["pss_bytes"] for s in settled)),
                    "settled_uss_bytes": int(statistics.median(s["uss_bytes"] for s in settled)),
                    "settled_rss_bytes": int(statistics.median(s["rss_bytes"] for s in settled)),
                    "root_cpu_percent_one_core": 100 * cpu / (last["elapsed_seconds"] - first["elapsed_seconds"]),
                    "late_cpu_percent_one_core": 100 * late_cpu / (late[-1]["elapsed_seconds"] - late[0]["elapsed_seconds"]),
                    "cpu_windows": windows,
                    "samples": samples,
                }
            finally:
                os.close(r)
                for process in (app, xvfb):
                    if process is not None and process.poll() is None:
                        process.terminate()
                        try:
                            process.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            process.kill()
                            process.wait()

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--upstream", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--evidence", required=True, type=Path)
    parser.add_argument("--host-netns", required=True)
    args = parser.parse_args()
    # Do not silently run an unqualified upstream client on the normal network.
    if os.getuid() == 0 or os.readlink("/proc/self/ns/net") == args.host_netns:
        raise SystemExit("requires unprivileged user and separate network namespace")
    args.evidence.mkdir(parents=True, exist_ok=True)
    executables = {"upstream": args.upstream.resolve(strict=True), "candidate": args.candidate.resolve(strict=True)}
    report = {
        "scenario": "offline fresh-profile demo, Xvfb 1280x800, software rendering, 60s per run; upstream label means pre-optimization hardened DIsRust",
        "source_commits": {"upstream": "e10007ebb3d3ba2c7f86b0fcd90522b61aef6187", "candidate": "80f611cf4e30137b01a2f82893b7720bd4b30f05"},
        "sha256": {k: hashlib.file_digest(v.open("rb"), "sha256").hexdigest() if hasattr(hashlib, "file_digest") else hashlib.sha256(v.read_bytes()).hexdigest() for k, v in executables.items()},
        "trials": [],
    }
    # Alternate run order. No concurrent app processes.
    try:
        for index, order in enumerate((("upstream", "candidate"), ("candidate", "upstream"), ("upstream", "candidate")), 1):
            for label in order:
                report["trials"].append(run_trial(executables[label], 60, label, index, args.evidence))
        metrics = ("first_visible_window_seconds", "settled_pss_bytes", "settled_uss_bytes", "settled_rss_bytes", "root_cpu_percent_one_core", "late_cpu_percent_one_core")
        report["median"] = {label: {metric: statistics.median(t[metric] for t in report["trials"] if t["label"] == label) for metric in metrics} for label in executables}
        report["status"] = "COMPLETE"
    except Exception as exc:
        report["status"] = "FAILED"
        report["error"] = str(exc)
        raise
    finally:
        (args.evidence / "comparison.json").write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps(report, indent=2))

if __name__ == "__main__":
    main()
