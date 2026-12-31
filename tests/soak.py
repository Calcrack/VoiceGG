"""Watches the running engine and writes one CSV line per second. It only reads: no audio, no names.

Usage: python soak.py <minutes> <out.csv>       Needs psutil.
At the end it prints a summary: dropouts with their time, memory growth, CPU and cleaning time.
"""
import csv, ctypes, json, os, sys, time
import psutil

minutes, path = float(sys.argv[1]), sys.argv[2]
session = ctypes.c_ulong()
ctypes.windll.kernel32.ProcessIdToSessionId(os.getpid(), ctypes.byref(session))
suffix = os.environ.get("VOICEGG_INSTANCE")
PIPE = r"\\.\pipe\VoiceGG-engine-%d%s" % (session.value, "-" + suffix if suffix else "")


def status():
    with open(PIPE, "r+b", buffering=0) as f:
        f.write(b'{"cmd":"status"}\n')
        b = b""
        while not b.endswith(b"\n"):
            b += f.read(65536)
    return json.loads(b)["value"]


def engine():
    here = [p for p in psutil.process_iter(["name", "create_time"]) if p.info["name"] == "voicegg-engine.exe"]
    return max(here, key=lambda p: p.info["create_time"])


COUNTS = ("output_glitches", "discontinuities", "dropped_samples")
rows, gone, states, process, last = [], 0, {}, None, None
psutil.cpu_percent(None)
end = time.time() + minutes * 60
with open(path, "w", newline="") as f:
    out = csv.writer(f)
    out.writerow(["time", "state", *COUNTS, "process_ms", "private_mb", "engine_cpu_percent", "pc_cpu_percent", "cushion_ms"])
    while time.time() < end:
        try:
            if process is None or not process.is_running():
                process = engine()
                process.cpu_percent(None)
            s = status()
            row = [time.strftime("%H:%M:%S"), s["state"], *(s[k] for k in COUNTS), round(s["process_ms"], 2),
                   round(process.memory_info().private / 2**20, 1),
                   round(process.cpu_percent(None) / psutil.cpu_count(), 2), psutil.cpu_percent(None), s.get("cushion_ms")]
            states[s["state"]] = states.get(s["state"], 0) + 1
            if last and row[2:5] != last[2:5]:
                print("  ", row[0], ", ".join(f"{k} +{a - b}" for k, a, b in zip(COUNTS, row[2:5], last[2:5]) if a != b),
                      f"(cleaning {row[5]} ms, PC {row[8]} %)", flush=True)
            last = row
            rows.append(row)
            out.writerow(row)
            f.flush()
        except (OSError, ValueError, psutil.Error):
            gone += 1  # restarting, closed or suspended
            process = None
        time.sleep(1)

if not rows:
    sys.exit("the engine never answered")
middle = lambda i: sorted(r[i] for r in rows)[len(rows) // 2]
print(f"{len(rows)} readings, {gone} without answer; states {states}")
print(f"cleaning: median {middle(5)} ms, highest {max(r[5] for r in rows)} ms per 10.7 ms block")
print(f"engine CPU: median {middle(7)} %; memory: {rows[0][6]} -> {rows[-1][6]} MB, highest {max(r[6] for r in rows)}")
