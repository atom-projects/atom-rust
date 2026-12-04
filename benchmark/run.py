#!/usr/bin/env python3
"""Load test for the PHP and Rust backends. Run it on the server that hosts both.

Usage: run.py <results.json> [seconds per run]
"""
import json, os, platform, re, subprocess, sys, threading, time, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
BACKENDS = {
    "php": {"url": "http://127.0.0.1:8088", "host": "plusemu.dev", "session": "plusemu_session"},
    "rust": {"url": "http://127.0.0.1:8100", "host": "rust.plusemu.dev", "session": "atom_rust_session"},
}
ENDPOINTS = {
    "status": "/api/v1/status",
    "bootstrap": "/api/v1/bootstrap",
    "articles": "/api/v1/articles",
    "article": "/api/v1/articles/atom-cms-has-been-installed",
    "rules": "/api/v1/rules",
    "online-count": "/api/online-count",
}
LEVELS = [1, 4, 16, 32, 64, 128, 256]
SESSIONS = 500
TICKS = os.sysconf("SC_CLK_TCK")
PAGE = os.sysconf("SC_PAGE_SIZE")


def sh(command):
    return subprocess.run(command, shell=True, capture_output=True, text=True).stdout.strip()


def children(parent):
    return [int(pid) for pid in sh(f"pgrep -P {parent}").split()]


def listener(port):
    pids = re.findall(r"pid=(\d+)", sh(f"sudo -n ss -ltnpH 'sport = :{port}'"))
    parents = {pid: sh(f"ps -o ppid= -p {pid}").strip() for pid in pids}
    roots = [int(pid) for pid in pids if parents[pid] and parents[pid] not in pids]
    return roots[0]


def groups():
    return {
        "php": [listener(9000), listener(8088)],
        "rust": [listener(8100)],
        "database": [listener(3306)],
        "redis": [listener(6379)],
    }


def stat(pid):
    try:
        fields = Path(f"/proc/{pid}/stat").read_text().rsplit(") ", 1)[1].split()
    except OSError:
        return None
    return {"own": int(fields[11]) + int(fields[12]), "reaped": int(fields[13]) + int(fields[14]), "rss": int(fields[21]) * PAGE}


def cpu_ticks(masters):
    ticks = {}
    for master in masters:
        for pid in [master] + children(master):
            own = stat(pid)
            if own:
                ticks[pid] = own["own"]
    return ticks


def memory_bytes(masters):
    total = 0
    for master in masters:
        for pid in [master] + children(master):
            try:
                rollup = Path(f"/proc/{pid}/smaps_rollup").read_text()
                total += int(re.search(r"^Pss:\s+(\d+)", rollup, re.M).group(1)) * 1024
            except (OSError, AttributeError):
                total += (stat(pid) or {"rss": 0})["rss"]
    return total


def make_sessions(name, backend):
    path = Path(f"/tmp/atom-bench-cookies-{name}.txt")
    lines = []
    for index in range(SESSIONS):
        request = urllib.request.Request(backend["url"] + "/api/v1/status", headers={
            "Host": backend["host"], "Accept": "application/json", "Referer": f"https://{backend['host']}/",
            "X-Forwarded-Proto": "https", "X-Forwarded-For": f"10.99.{index // 250}.{index % 250 + 1}",
        })
        with urllib.request.urlopen(request) as response:
            cookies = [value.split(";")[0] for key, value in response.getheaders() if key.lower() == "set-cookie"]
        session = [cookie for cookie in cookies if cookie.startswith(backend["session"] + "=")]
        if not session:
            raise SystemExit(f"{name} did not start a session")
        lines.append("; ".join(cookies))
    path.write_text("\n".join(lines) + "\n")
    return path


def wrk(backend, cookies, path, connections, seconds):
    env = dict(os.environ, BENCH_COOKIES=str(cookies), BENCH_HOST=backend["host"])
    command = ["wrk", "-t", str(min(connections, 4)), "-c", str(connections), "-d", f"{seconds}s",
               "--timeout", "10s", "-s", str(HERE / "visitor.lua"), backend["url"] + path]
    output = subprocess.run(command, env=env, capture_output=True, text=True).stdout
    return json.loads(re.search(r"^RESULT (.*)$", output, re.M).group(1))


def measure(name, backend, cookies, path, connections, seconds, pids):
    first = {group: cpu_ticks(masters) for group, masters in pids.items()}
    last = {group: dict(ticks) for group, ticks in first.items()}
    running = threading.Event()

    def sample():
        for group, masters in pids.items():
            last[group].update(cpu_ticks(masters))

    def watch():
        while not running.wait(0.5):
            sample()

    watcher = threading.Thread(target=watch)
    watcher.start()
    result = wrk(backend, cookies, path, connections, seconds)
    running.set()
    watcher.join()
    sample()
    result["cpu_seconds"] = {
        group: round(sum(ticks - first[group].get(pid, 0) for pid, ticks in last[group].items()) / TICKS, 2)
        for group in pids
    }
    result["memory_bytes"] = memory_bytes(pids[name])
    result["rps"] = round(result["requests"] / result["seconds"], 1)
    return result


def main():
    target = Path(sys.argv[1])
    seconds = int(sys.argv[2]) if len(sys.argv) > 2 else 8
    pids = groups()
    cookies = {name: make_sessions(name, backend) for name, backend in BACKENDS.items()}
    idle = {name: memory_bytes(pids[name]) for name in BACKENDS}
    runs = []
    for endpoint, path in ENDPOINTS.items():
        for name, backend in BACKENDS.items():
            wrk(backend, cookies[name], path, 16, 3)
        for connections in LEVELS:
            for name, backend in BACKENDS.items():
                time.sleep(2)
                result = measure(name, backend, cookies[name], path, connections, seconds, pids)
                result.update(backend=name, endpoint=endpoint, connections=connections)
                runs.append(result)
                print(endpoint, connections, name, result["rps"], result["percentiles_ms"][49], result["bad_status"], flush=True)
    report = {
        "measured_at": time.strftime("%Y-%m-%d %H:%M %Z"),
        "seconds_per_run": seconds,
        "machine": {
            "cpu": sh("lscpu | sed -n 's/^Model name: *//p'"),
            "cores": os.cpu_count(),
            "memory_gb": round(os.sysconf("SC_PHYS_PAGES") * PAGE / 2**30),
            "kernel": platform.release(),
        },
        "endpoints": ENDPOINTS,
        "levels": LEVELS,
        "idle_memory_bytes": idle,
        "runs": runs,
    }
    target.write_text(json.dumps(report))


if __name__ == "__main__":
    main()
