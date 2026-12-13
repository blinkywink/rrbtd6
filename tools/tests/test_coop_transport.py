"""Exercise two real clients over relays, including incompatible invite rejection.

Build first: cargo build --profile game -p rrbtd6-coop --bin coop-probe
Pass the built coop-probe executable as the first argument. No game assets required.
"""
import argparse
import json
import subprocess
import tempfile
import time
import shutil
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--mods", action="store_true", help="Transfer a host-selected data mod before room readiness")
    parser.add_argument("--match", action="store_true", help="Verify match loading and 120 ordered command batches")
    parser.add_argument("--desync", action="store_true", help="Verify different initial simulation checksums stop the match")
    parser.add_argument("--drop", action="store_true", help="With --match: the guest's connection drops at frame 30 and it rejoins")
    parser.add_argument("--crash", action="store_true", help="With --match: the guest's process ends at frame 30; a new one rejoins with its ticket")
    parser.add_argument("--host-crash", action="store_true", help="With --match: the host's process ends at frame 30; slot 1 takes over and the old host rejoins")
    parser.add_argument("--host-outage", action="store_true", help="With --match: the host's network goes for 6 s at frame 30; the others take over and the old host joins them")
    parser.add_argument("--codes", action="store_true", help="Guests join by the host's short room code (RRBTD6_ROOM_SERVICE: the room code service, e.g. wrangler dev)")
    parser.add_argument("--players", type=int, choices=(2, 3, 4), default=2)
    args = parser.parse_args()
    exe = str(args.executable.resolve(strict=True))
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    with tempfile.TemporaryDirectory(prefix="rrbtd6-coop-test-") as directory:
        root = Path(directory)
        mode = ["--match"] if args.match or args.desync else []
        if args.desync:
            mode.append("--desync")
        mode.append(f"--players={args.players}")
        if args.mods:
            mode.append("--mods")
        if args.drop:
            mode.append("--drop")
        if args.crash:
            mode.append("--crash")
        if args.host_crash:
            mode.append("--host-crash")
        if args.codes:
            mode.append("--codes")
        if args.host_outage:
            mode.append("--host-outage")
        host = subprocess.Popen([exe, "host", directory, "--relay-only", *mode],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                creationflags=flags)
        try:
            deadline = time.monotonic() + 40
            while not (root / "invite.txt").exists():
                if host.poll() is not None:
                    raise RuntimeError("Host exited before creating its invite")
                if time.monotonic() > deadline:
                    raise TimeoutError("Relay did not become available")
                time.sleep(0.1)
            for options in (["--mismatch", "--expect-reject"],
                            ["--wrong-token", "--expect-reject"]):
                subprocess.run([exe, "join", directory, "--relay-only", *mode, *options],
                               check=True, timeout=45, creationflags=flags)
            guests = []
            for slot in range(1, args.players):
                guest = root / f"guest-{slot}"
                guest.mkdir()
                shutil.copyfile(root / "invite.txt", guest / "invite.txt")
                if args.codes:
                    deadline = time.monotonic() + 30
                    while not (root / "code.txt").exists():
                        if time.monotonic() > deadline:
                            raise TimeoutError("The host never got a room code")
                        time.sleep(0.1)
                    shutil.copyfile(root / "code.txt", guest / "code.txt")
                guests.append(guest)
            def join(guest):
                subprocess.run([exe, "join", str(guest), "--relay-only", *mode],
                               check=True, timeout=150 if args.host_crash or args.host_outage else 45, creationflags=flags)
                if args.crash:
                    # A new process, as after restarting the game: back in with the saved ticket.
                    subprocess.run([exe, "rejoin", str(guest), "--relay-only", "--check-rejoin", *mode],
                                   check=True, timeout=90, creationflags=flags)
            with ThreadPoolExecutor(max_workers=args.players) as pool:
                joined = pool.map(join, guests)
                if args.host_crash:
                    # The host's process ends at frame 30; a new one comes back with its ticket.
                    if host.wait(timeout=90) != 0:
                        raise RuntimeError("Host verification failed")
                    subprocess.run([exe, "rejoin", directory, "--relay-only", "--check-rejoin", *mode],
                                   check=True, timeout=150, creationflags=flags)
                list(joined)
            if host.wait(timeout=60 if args.crash or args.host_outage else 15) != 0:
                raise RuntimeError("Host verification failed")
            if args.desync:
                assert json.loads((root / "host-desync.json").read_text())["stopped"] is True
                for guest in guests:
                    assert json.loads((guest / "join-desync.json").read_text())["stopped"] is True
                print("Relay match: different initial checksums stopped both clients before simulation")
                return
            if args.match:
                host_result = json.loads((root / ("join-match.json" if args.host_crash else "host-match.json")).read_text())
                if args.host_crash:
                    # (Guests join at once, so any folder may hold slot 1.)
                    hosts = [json.loads((g / "join-match.json").read_text())["hosting"] for g in guests]
                    assert hosts.count(True) == 1, "No single player took over"
                    assert host_result["reconnected"] is True
                for guest in guests:
                    guest_result = json.loads((guest / "join-match.json").read_text())
                    same = ("frames", "digest", "settings")
                    assert [host_result[k] for k in same] == [guest_result[k] for k in same], "Client command histories differ"
                    if args.drop or args.crash:
                        assert guest_result["reconnected"] is True, "The guest never rejoined"
                assert host_result["frames"] == 120
                print(f"Relay match: {args.players} players, 120 ordered frames with matching command-history checksums"
                      + (" (the guest dropped at frame 30 and rejoined)" if args.drop else "")
                      + (" (the guest's process ended at frame 30; a new one rejoined and replayed the match)" if args.crash else "")
                      + (" (the host's process ended at frame 30; slot 1 took over and the old host rejoined)" if args.host_crash else "")
                      + (f" (the host's network went at frame 30; {'it' if host_result.get('hosting') else 'another player'} hosted the rest, nothing replayed)" if args.host_outage else ""))
                return
            for path in [root / "host-result.json", *(guest / "join-result.json" for guest in guests)]:
                result = json.loads(path.read_text())
                assert all(value is True for key, value in result.items() if key not in ("rttMs", "profiles")), result
                if "profiles" in result:
                    assert result["profiles"] == args.players - 1, f"public profiles seen: {result}" 
                print(path.name, result)
        finally:
            if host.poll() is None:
                host.terminate()
                host.wait(timeout=5)


if __name__ == "__main__":
    main()
