"""Checks the scripts that pick the game's test program out of `cargo test --no-run --message-format=json`.

    python3 tools/check_test_exe_pick.py                 # the scripts filter on "test":true
    python3 tools/check_test_exe_pick.py cargo.json      # ... and pick the right program from this build

The recording scripts (tools/rec/compare.sh and the others) build the game's tests once, then run the
test program directly, many times. Cargo prints a line per program it built; a script picks the line for
the game's own test program. With only that one program it can't go wrong, but once the package has a
second one (an integration test in renderer/tests/, a library, the plain game program that integration
tests need), a script that only takes the last "executable" line can run the wrong program, the game
itself included. So each script must keep test builds only ("profile":{... "test":true}) and the
btd6-game target only.

Without an argument this finds every such pick in the repository (shell, PowerShell, Python and workflow
files that ask cargo for --message-format=json and read "executable"), checks that each filters on
"test":true, and runs each one over a made-up cargo stream where the wrong programs come last.
With a file of real cargo output (the game-mods CI job's build), it also runs each pick over that and
checks it gets the game's test program; when that build has more than one test program, it says which.
Exit status 1 on any failure.
"""
import json
import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PACKAGE_TARGET = "btd6-game"  # the game's binary target, whose test build holds compare_recording
MARKER = "--message-format=json"
SKIP_DIRS = {".git", "target", "node_modules", "local_extracted", "research", "__pycache__"}
SUFFIXES = (".sh", ".ps1", ".py", ".yml", ".yaml")


def _end_of_substitution(text):
    """Index of the ")" that closes the $( ... ) the text is in, skipping quoted parts; len(text) if none."""
    quote = None
    depth = 0
    i = 0
    while i < len(text):
        c = text[i]
        if quote:
            if c == "\\" and quote == '"':
                i += 2
                continue
            if c == quote:
                quote = None
        elif c in "'\"":
            quote = c
        elif c == "(":
            depth += 1
        elif c == ")":
            if depth == 0:
                return i
            depth -= 1
        elif c == "\n":
            return i
        i += 1
    return len(text)


def picks(root=ROOT):
    """(path, pipeline) for every command that reads "executable" from cargo's JSON. The pipeline is the
    shell text after the cargo command, starting with the first "|"; escaped quotes inside a quoted
    remote command (tools/rec/mac_compare.sh) are unescaped."""
    found = []
    for dirpath, dirs, files in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS and not d.startswith("."))
        if os.path.relpath(dirpath, root) == ".":
            dirs.append(".github")
        for name in sorted(files):
            if not name.endswith(SUFFIXES):
                continue
            path = os.path.join(dirpath, name)
            if os.path.abspath(path) == os.path.abspath(__file__):
                continue
            try:
                with open(path, encoding="utf-8") as f:
                    text = f.read()
            except (UnicodeDecodeError, OSError):
                continue
            start = 0
            while (at := text.find(MARKER, start)) >= 0:
                start = at + len(MARKER)
                rest = text[start:].replace("\\\n", " ")
                if '\\"' in rest.split("\n", 1)[0]:
                    rest = rest.replace('\\"', '"').replace("\\$", "$")
                rest = rest[:_end_of_substitution(rest)]
                if "executable" not in rest or "|" not in rest:
                    continue
                found.append((os.path.relpath(path, root).replace(os.sep, "/"), rest[rest.index("|"):].strip()))
    return found


def run(pipeline, stream):
    """The pipeline's output (stripped) for this cargo JSON on its standard input."""
    bash = shutil.which("bash")
    if bash is None:
        raise RuntimeError("bash not found")
    out = subprocess.run([bash, "-c", pipeline[1:]], input=stream, capture_output=True, text=True, timeout=60)
    return out.stdout.strip()


def artifact(name, kind, test, exe):
    """One compiler-artifact line as cargo prints it (target.test is true for most targets; profile.test
    is what marks a test build)."""
    return json.dumps({
        "reason": "compiler-artifact", "package_id": "path+file:///r/renderer#btd6-game@0.1.0",
        "target": {"kind": [kind], "crate_types": [kind], "name": name, "src_path": "/r/src/main.rs",
                   "edition": "2024", "doc": True, "doctest": False, "test": True},
        "profile": {"opt_level": "3", "debuginfo": 0, "debug_assertions": False, "overflow_checks": False,
                    "test": test},
        "features": [], "filenames": [exe], "executable": exe, "fresh": True}, separators=(",", ":"))


def made_up_stream():
    """The game's test program first, then the programs that a careless pick would take: an integration
    test, a library's tests and the plain game program, which cargo builds for integration tests."""
    lines = [
        json.dumps({"reason": "build-script-executed", "package_id": "x", "out_dir": "/r/out"}),
        artifact(PACKAGE_TARGET, "bin", True, "/r/deps/btd6_game-right"),
        artifact("replay_it", "test", True, "/r/deps/replay_it-wrong"),
        artifact("btd6_game", "lib", True, "/r/deps/btd6_game_lib-wrong"),
        artifact(PACKAGE_TARGET, "bin", False, "/r/btd6-game-wrong"),
        json.dumps({"reason": "build-finished", "success": True}),
    ]
    return "\n".join(lines) + "\n", "/r/deps/btd6_game-right"


def right_program(stream):
    """The game's test program in a real cargo stream, and every test program the build made."""
    right, tests = None, []
    for line in stream.splitlines():
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get("reason") != "compiler-artifact" or not msg.get("executable"):
            continue
        if msg["profile"].get("test"):
            tests.append(f'{msg["target"]["name"]} ({"/".join(msg["target"]["kind"])})')
            if msg["target"]["name"] == PACKAGE_TARGET and "bin" in msg["target"]["kind"]:
                right = msg["executable"]
    return right, tests


def check(stream=None, root=ROOT):
    """Problems found, as lines; empty when every pick is right."""
    problems = []
    found = picks(root)
    if not found:
        return ["no script picks a program from cargo's --message-format=json (the search is broken)"]
    sample, want = made_up_stream()
    real_want = None
    if stream is not None:
        real_want, tests = right_program(stream)
        if real_want is None:
            problems.append(f"the cargo output has no test build of the {PACKAGE_TARGET} program")
        elif len(tests) > 1:
            print(f"this build made {len(tests)} test programs: " + ", ".join(tests))
    for path, pipeline in found:
        if '"test":true' not in pipeline:
            problems.append(f'{path}: keep only test builds: add  grep \'"profile":{{[^}}]*"test":true\'  to the pick')
            continue
        got = run(pipeline, sample)
        if got != want:
            problems.append(f"{path}: picks {got or 'nothing'!r} from a build with several programs, not the game's tests")
        if real_want:
            got = run(pipeline, stream)
            if got != real_want:
                problems.append(f"{path}: picks {got or 'nothing'!r} from this build, not {real_want!r}")
    return problems


def main(argv):
    stream = None
    if len(argv) > 1:
        with open(argv[1], encoding="utf-8") as f:
            stream = f.read()
    problems = check(stream)
    for p in problems:
        print("error:", p)
    if not problems:
        print(f"ok: {len(picks())} scripts pick the game's test program")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
