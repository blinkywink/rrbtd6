"""Prints the game's test program from cargo's JSON build messages.

    cargo test -p btd6-game --no-run --message-format=json | python3 tools/rec/pick_test_exe.py
    python3 tools/rec/pick_test_exe.py cargo.json

The recording scripts (compare.sh, cash_sweep.sh, rec_runner.sh, mac_compare.sh) build the game's tests
once, then run that program many times. Cargo prints one line per thing it built. Matching text in those
lines picks the wrong program: "test":true also sits in the target object of the plain game program, and
newer cargo puts programs under build/<package>/<hash>/out/ instead of deps/. So this parses each line
and keeps the one that is a compiler-artifact of the btd6-game target built as a test (profile.test).
Exit status 1, with a message on stderr, when the stream has no such program.
"""
import json
import sys

TARGET = "btd6-game"


def pick(lines):
    """The executable of the last test build of the btd6-game target in `lines`, or None."""
    found = None
    for line in lines:
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if not isinstance(msg, dict) or msg.get("reason") != "compiler-artifact":
            continue
        target = msg.get("target") or {}
        profile = msg.get("profile") or {}
        exe = msg.get("executable")
        if target.get("name") == TARGET and profile.get("test") is True and exe:
            found = exe
    return found


def main(argv):
    if len(argv) > 1:
        with open(argv[1], encoding="utf-8", errors="replace") as f:
            exe = pick(f)
    else:
        exe = pick(sys.stdin)
    if not exe:
        print("pick_test_exe: no test build of %s in cargo's output" % TARGET, file=sys.stderr)
        return 1
    print(exe)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
