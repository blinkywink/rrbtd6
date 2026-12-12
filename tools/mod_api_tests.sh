#!/bin/sh
# The official mod API v2 test suite: everything that checks the mod API, run together, with no
# skips. See docs/dev/MOD_API_V2_TESTS.md for what each part covers.
#
#   sh tools/mod_api_tests.sh            # build the examples, then run all four parts
#   sh tools/mod_api_tests.sh --quick    # only the host tests that need nothing extracted or built
#
# Needs: a Rust toolchain with the wasm32-unknown-unknown target (RTD6_WASM_TOOLCHAIN=<dir with
# rustup/ and cargo/> to point at another one, see tools/mod_examples/build_all.sh), python3, and for
# the full run the game data extracted into local_extracted/ (setup). Tests that need the examples
# fail, not skip, when they are not built.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
if [ "${1:-}" = "--quick" ]; then
  exec cargo test --bin btd6-game mod
fi
[ -f local_extracted/game/game.json ] || { echo "local_extracted/game/game.json is missing: run setup first (the API tests that play real games need it)" >&2; exit 1; }

echo "== 1/4 examples (every one built with the current SDK)"
sh tools/mod_examples/build_all.sh

echo "== 2/4 Rust SDK (native)"
cargo test --manifest-path tools/modsdk-rs/Cargo.toml --quiet

echo "== 3/4 Python SDK"
# (Through a file: a pipe into tail would report tail's status and hide a failure.)
mkdir -p "$root/target"
python3 -I tools/tests/test_modsdk.py >"$root/target/modsdk-tests.log" 2>&1 || { tail -20 "$root/target/modsdk-tests.log"; exit 1; }
tail -3 "$root/target/modsdk-tests.log"

echo "== 4/4 host: manifest, content, entities, events, statuses, visuals, projectiles, input, camera,"
echo "          shaders, presentation, versus, heroes, co-op agreement, and every example mod"
# (The ignored ones need the extracted game data or built examples; the ones left out are timings,
# probes and one-off prints, run on their own: mod_bench, *_cost, sim_only_mod_digest, ...)
cargo test --bin btd6-game mod -- --include-ignored \
  --skip mod_bench --skip mod_hook_cost --skip bulk_read_costs --skip presentation_frame_cost \
  --skip presentation_interface_cost --skip rhai_presentation_cost --skip wasm_checksum_cost \
  --skip sim_only_mod_digest --skip live_catalog_lists_installs_and_caches_art --skip compose_cached_packages \
  --skip print_trusted_keys --skip vorbis_matches_fmod_decode --skip portal_monkey_mod_behaves_end_to_end
