#!/usr/bin/env python3
"""Recorder panel: a local web page to start and pause real-game recording, for leaving the PC
recording while it is not in use.

    python -I tools/rec/recorder_panel.py            # serve http://127.0.0.1:8765 (this PC only)
    python -I tools/rec/recorder_panel.py --fill     # queue every scenario the Mac has no recording of

Start runs tools/mod/record.sh in batches (RECORD_BATCH=1 RECORD_SPEED=10) over the queue. Each
recording that lands is copied to the Mac (pending/<set>/, the set named after the scenario's folder
under tools/mod/scenarios), its size checked there, and only then deleted here. Pause stops
record.sh the way Ctrl+C does (the game closes; monitor and console settings are put back); the
scenario it was in the middle of stays queued and is recorded again from the start next time.

State (queue, log) lives in research/dumps/recorder_panel/ (git-ignored).
"""
import json
import os
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCN = ROOT / "tools/mod/scenarios"
STATE = ROOT / "research/dumps/recorder_panel"
STAGE = STATE / "staging"
QUEUE = STATE / "queue.json"
LOG = STATE / "record.log"
PIDFILE = STATE / "record.pid"
BASH = r"C:\Program Files\Git\bin\bash.exe"
MAC = "evan@10.1.10.221"
MAC_KEY = "~/.ssh/verity_mac"
MAC_RECS = "rrbtd6-regress/research/dumps/recordings"
CHUNK = 200  # scenarios per record.sh batch (one game launch; record.sh relaunches only after a crash or stall)
PORT = 8765

lock = threading.RLock()
state = {"running": False, "phase": "paused", "current": "", "note": "", "uploaded": 0, "worker": None,
         "proc": None, "events": []}


def event(msg):
    line = time.strftime("%H:%M:%S ") + msg
    with lock:
        state["events"] = (state["events"] + [line])[-40:]
    with open(STATE / "panel.log", "a", encoding="utf-8") as f:
        f.write(line + "\n")


def load_queue():
    try:
        return json.loads(QUEUE.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []


def save_queue(q):
    tmp = QUEUE.with_suffix(".tmp")
    tmp.write_text(json.dumps(q, indent=0), encoding="utf-8")
    os.replace(tmp, QUEUE)


def set_name(path):
    rel = Path(path).parent.relative_to(SCN)
    return "_".join(rel.parts) or "misc"


def bash(cmd, timeout=600, stdin=None):
    return subprocess.run([BASH, "-lc", cmd], input=stdin, capture_output=True, timeout=timeout,
                          creationflags=subprocess.CREATE_NO_WINDOW)


def mac(cmd, timeout=300, stdin=None):
    return bash(f"ssh -o ConnectTimeout=10 -i {MAC_KEY} {MAC} {json.dumps(cmd)}", timeout, stdin)


def fill():
    """Queue every scenario under tools/mod/scenarios that the Mac has no recording of."""
    r = mac(f"cd {MAC_RECS} && find . -name '*.rec' -o -name '*.rec.gz' | sed 's#.*/##; s#[.]rec[.]gz##; s#[.]rec##'", 300)
    if r.returncode != 0:
        sys.exit("fill: can't list the Mac's recordings: " + r.stderr.decode(errors="replace"))
    have = set(r.stdout.decode().split())
    q = load_queue()
    queued = {e["name"] for e in q}
    added = 0
    for p in sorted(SCN.rglob("*.json")):
        name = p.stem
        # (Loose files at the top are probes; map dumps and FX captures run separately, at speed 1.)
        if name in have or name in queued or name.startswith("_") or set_name(p) in ("misc", "mapdump", "visual"):
            continue
        try:  # (tower lists and other helper JSON sit beside the scenarios)
            m = json.loads(p.read_text(encoding="utf-8")).get("map")
            if not isinstance(m, str) or m == "CustomMap":  # (CustomMap needs a map the game lacks)
                continue
        except (ValueError, AttributeError):
            continue
        q.append({"name": name, "path": str(p.relative_to(ROOT)).replace("\\", "/"), "set": set_name(p),
                  "status": "pending"})
        queued.add(name)
        added += 1
    # Short sets first: full games (fullgame*, full140) last.
    q.sort(key=lambda e: (e["status"] != "pending", e["set"].startswith("full"), e["set"], e["name"]))
    save_queue(q)
    print(f"queued {added} (queue: {sum(e['status'] == 'pending' for e in q)} pending)")


def upload(name):
    """Copy name.rec (and its .fx/.perf/screenshots) to the Mac's pending/<set>/, check the size
    there, then delete the local files. True once it's safely on the Mac."""
    q = load_queue()
    entry = next((e for e in q if e["name"] == name), None)
    folder = f"pending/{entry['set']}" if entry else "pending/_panel"
    files = [p for p in STAGE.iterdir() if p.name == f"{name}.rec" or p.name in (f"{name}.fx", f"{name}.perf")
             or (p.name.startswith(f"{name}_") and p.suffix == ".png")]
    rec = STAGE / f"{name}.rec"
    if not rec.exists():
        return False
    size = rec.stat().st_size
    names = " ".join(json.dumps(p.name) for p in files)
    stage = STAGE.as_posix()
    r = bash(f"cd {json.dumps(stage)} && tar -cf - {names} | ssh -o ConnectTimeout=10 -i {MAC_KEY} {MAC} "
             f"'mkdir -p {MAC_RECS}/{folder} && cd {MAC_RECS}/{folder} && tar -xf - && stat -f %z {name}.rec'", 900)
    got = r.stdout.decode().strip().splitlines()[-1:] if r.returncode == 0 else []
    if got != [str(size)]:
        event(f"{name}: upload to the Mac failed ({r.stderr.decode(errors='replace').strip()[-120:]}); kept here, will retry")
        return False
    for p in files:
        p.unlink(missing_ok=True)
    with lock:
        state["uploaded"] += 1
    if entry:
        entry["status"] = "done"
        save_queue(q)
    event(f"{name}: recorded, on the Mac ({folder}), deleted here")
    return True


def drop_maps():
    """record.sh copies every map dump (<map>.map, custom map bakes) out with each batch; the Mac
    already keeps them (top-level), so the copies here just go."""
    for p in STAGE.iterdir():
        if p.suffix == ".map" or p.name.endswith("_bake.png"):
            p.unlink(missing_ok=True)


def sweep():
    for p in sorted(STAGE.glob("*.rec")):
        if p.name.endswith(".partial.rec"):
            p.unlink(missing_ok=True)  # an interrupted attempt: recorded again from the start
            continue
        upload(p.stem)
    drop_maps()


def mark_failed_from_log(names):
    try:
        text = LOG.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return
    failed = {n for n in names if f"{n}: FAILED (twice)" in text}
    if failed:
        q = load_queue()
        for e in q:
            if e["name"] in failed:
                e["status"] = "failed"
                event(f"{e['name']}: failed twice in the game, skipped")
        save_queue(q)


def current_from_log():
    try:
        lines = LOG.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return ""
    for l in reversed(lines[-30:]):
        if ": SimRecorder done" in l or ": FAILED" in l or ": retrying" in l or ": stalled" in l:
            return l.strip()[:120]
    return lines[-1].strip()[:120] if lines else ""


def worker():
    try:
        work()
    except Exception as e:  # (pythonw has no console: the error goes on the page)
        import traceback
        event("stopped on an error: " + "".join(traceback.format_exception_only(e)).strip())
        with open(STATE / "panel.log", "a", encoding="utf-8") as f:
            traceback.print_exc(file=f)
        with lock:
            state["running"] = False
            state["phase"] = "paused"
            state["worker"] = None


def work():
    event("started")
    while True:
        with lock:
            if not state["running"]:
                break
        sweep()
        chunk = [e for e in load_queue() if e["status"] == "pending"][:CHUNK]
        if not chunk:
            event("queue empty: nothing left to record")
            with lock:
                state["running"] = False
            break
        names = [e["name"] for e in chunk]
        # (The batch goes in a file: a long command line's quotes get mangled on the way to bash.)
        (STATE / "batch.txt").write_text(" ".join(e["path"] for e in chunk), encoding="utf-8")
        LOG.write_text("", encoding="utf-8")
        cmd = (f"cd '{ROOT.as_posix()}' && echo $$ > '{PIDFILE.as_posix()}' && "
               f"RECORD_BATCH=1 RECORD_SPEED=10 OUT='{STAGE.as_posix()}' "
               f"exec sh tools/mod/record.sh $(cat '{(STATE / 'batch.txt').as_posix()}') >> '{LOG.as_posix()}' 2>&1")
        with lock:
            state["phase"] = "recording"
            state["current"] = f"batch of {len(chunk)}: {names[0]} …"
        proc = subprocess.Popen([BASH, "-lc", cmd], creationflags=subprocess.CREATE_NO_WINDOW)
        with lock:
            state["proc"] = proc
        while proc.poll() is None:
            time.sleep(3)
            with lock:
                state["current"] = current_from_log() or state["current"]
            for p in STAGE.glob("*.rec"):
                if p.stem in names and not p.name.endswith(".partial.rec"):
                    upload(p.stem)
        with lock:
            state["proc"] = None
        if proc.returncode not in (0, 130, 143) and not LOG.read_text(encoding="utf-8", errors="replace").strip():
            event(f"record.sh didn't start (exit {proc.returncode}); paused")
            with lock:
                state["running"] = False
            break
        mark_failed_from_log(names)
        sweep()
    with lock:
        state["phase"] = "paused"
        state["current"] = ""
        state["worker"] = None
    event("paused" if not load_queue() or any(e["status"] == "pending" for e in load_queue()) else "finished")


def start():
    with lock:
        if state["running"]:
            return
        state["running"] = True
        t = threading.Thread(target=worker, daemon=True)
        state["worker"] = t
        t.start()


def pause():
    with lock:
        if not state["running"]:
            return
        state["running"] = False
        state["phase"] = "pausing"
        proc = state["proc"]
    if proc is None:
        return

    def stop():
        # TERM to record.sh: its trap closes the game and puts the monitor/console settings back.
        pid = PIDFILE.read_text().strip() if PIDFILE.exists() else ""
        if pid:
            bash(f"kill -TERM {pid} 2>/dev/null", 30)
        for _ in range(60):
            if proc.poll() is not None:
                break
            time.sleep(1)
        if proc.poll() is None:
            event("record.sh didn't stop in 60 s: ending it and closing the game")
            subprocess.run(["taskkill", "/PID", str(proc.pid), "/T", "/F"], capture_output=True)
            subprocess.run(["taskkill", "/IM", "BloonsTD6.exe", "/F"], capture_output=True)
        event("game closed; the scenario in progress stays queued")
    threading.Thread(target=stop, daemon=True).start()


PAGE = """<!doctype html><html><head><meta charset="utf-8"><title>RustTD6 recorder</title>
<style>
body{font:15px system-ui,sans-serif;background:#16181d;color:#e6e6e6;margin:0;padding:28px;max-width:860px}
h1{font-size:20px;margin:0 0 18px} .row{display:flex;gap:12px;align-items:center;margin-bottom:18px}
button{font:600 16px system-ui;padding:12px 26px;border:0;border-radius:8px;cursor:pointer}
#start{background:#2e9d5b;color:#fff} #pause{background:#c9473d;color:#fff} button:disabled{opacity:.35;cursor:default}
.pill{padding:5px 12px;border-radius:99px;font-weight:600} .recording{background:#2e9d5b33;color:#6fe09b}
.paused{background:#ffffff1a;color:#bbb} .pausing{background:#c9473d33;color:#f08a80}
table{border-collapse:collapse;width:100%;margin:8px 0 18px} td,th{padding:4px 8px;text-align:left;border-bottom:1px solid #ffffff14}
th{color:#999;font-weight:500} td.n{text-align:right;font-variant-numeric:tabular-nums}
pre{background:#0e0f12;padding:10px;border-radius:8px;font-size:12.5px;white-space:pre-wrap;max-height:300px;overflow:auto}
.muted{color:#999}
</style></head><body>
<h1>RustTD6 recorder</h1>
<div class="row"><button id="start" onclick="act('start')">Start recording</button>
<button id="pause" onclick="act('pause')">Pause</button><span id="phase" class="pill"></span></div>
<div id="current" class="muted"></div>
<p id="totals"></p>
<table><thead><tr><th>Set</th><th style="text-align:right">Left</th><th style="text-align:right">Done</th><th style="text-align:right">Failed</th></tr></thead><tbody id="sets"></tbody></table>
<div class="muted">Recent</div><pre id="events"></pre>
<p class="muted">Pause closes the game; whatever it was recording is redone from the start next time.
Finished recordings go to the Mac and are deleted from this PC once their size checks out there.</p>
<script>
async function act(a){await fetch('/'+a,{method:'POST'});tick()}
async function tick(){
 const s=await (await fetch('/status')).json();
 const ph=document.getElementById('phase');ph.textContent=s.phase;ph.className='pill '+s.phase;
 document.getElementById('start').disabled=s.running;document.getElementById('pause').disabled=!s.running;
 document.getElementById('current').textContent=s.current||'';
 document.getElementById('totals').textContent=s.pending+' left · '+s.done+' done · '+s.failed+' failed · '+s.uploaded+' sent to the Mac this session';
 document.getElementById('sets').innerHTML=s.sets.map(r=>'<tr><td>'+r[0]+'</td><td class=n>'+r[1]+'</td><td class=n>'+r[2]+'</td><td class=n>'+r[3]+'</td></tr>').join('');
 document.getElementById('events').textContent=s.events.slice().reverse().join('\\n');
}
tick();setInterval(tick,2000);
</script></body></html>"""


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def send(self, code, body, ctype):
        b = body.encode()
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        if self.path == "/":
            return self.send(200, PAGE, "text/html; charset=utf-8")
        if self.path == "/status":
            q = load_queue()
            sets = {}
            for e in q:
                r = sets.setdefault(e["set"], [0, 0, 0])
                r[{"pending": 0, "done": 1, "failed": 2}.get(e["status"], 0)] += 1
            rows = sorted(([k] + v for k, v in sets.items()), key=lambda r: (-r[1], r[0]))
            with lock:
                s = {"running": state["running"], "phase": state["phase"], "current": state["current"],
                     "uploaded": state["uploaded"], "events": state["events"]}
            s.update(pending=sum(r[1] for r in rows), done=sum(r[2] for r in rows), failed=sum(r[3] for r in rows),
                     sets=rows)
            return self.send(200, json.dumps(s), "application/json")
        self.send(404, "not found", "text/plain")

    def do_POST(self):
        # Only this page may press the buttons (a page elsewhere can't post across origins here).
        origin = self.headers.get("Origin", "")
        if origin and origin not in (f"http://127.0.0.1:{PORT}", f"http://localhost:{PORT}"):
            return self.send(403, "forbidden", "text/plain")
        if self.path == "/start":
            start()
        elif self.path == "/pause":
            pause()
        else:
            return self.send(404, "not found", "text/plain")
        self.send(200, "ok", "text/plain")


def main():
    STATE.mkdir(parents=True, exist_ok=True)
    STAGE.mkdir(parents=True, exist_ok=True)
    if "--fill" in sys.argv:
        return fill()
    srv = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    event("panel open at http://127.0.0.1:%d" % PORT)
    try:
        srv.serve_forever()
    finally:
        pause()


if __name__ == "__main__":
    main()
