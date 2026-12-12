#!/bin/sh
# Builds every example mod with the current Rust SDK (tools/modsdk-rs) and bakes the manifests, so the
# host tests that load a built example run against it (they fail, not skip, when one is missing).
#
#   sh tools/mod_examples/build_all.sh            # all examples
#   sh tools/mod_examples/build_all.sh leak-insurance orbit-camera
#
# Needs a Rust toolchain with the wasm32-unknown-unknown target. If `rustup target list --installed`
# does not list it, point RUSTUP_HOME / CARGO_HOME at one that does (RTD6_WASM_TOOLCHAIN=<dir> with
# rustup/ and cargo/ inside is shorthand for that).
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
if [ -n "${RTD6_WASM_TOOLCHAIN:-}" ]; then
  export RUSTUP_HOME="$RTD6_WASM_TOOLCHAIN/rustup" CARGO_HOME="$RTD6_WASM_TOOLCHAIN/cargo"
  PATH="$CARGO_HOME/bin:$PATH"
fi
if [ "$#" -gt 0 ]; then examples="$*"; else
  examples="$(cd "$here" && for d in */; do d="${d%/}"; [ -f "$d/mod.py" ] && echo "$d"; done)"
fi
for e in $examples; do
  dir="$here/$e"
  [ -f "$dir/mod.py" ] || { echo "no such example: $e" >&2; exit 1; }
  if [ -f "$dir/Cargo.toml" ]; then
    echo "== $e: cargo build (wasm32)"
    (cd "$dir" && cargo build --release --target wasm32-unknown-unknown --quiet)
  fi
  echo "== $e: modsdk build"
  python3 -I "$root/tools/modsdk.py" build "$dir/mod.py" --out "$dir/out/mod.json" >/dev/null
done
echo "built: $(echo $examples | wc -w | tr -d ' ') examples"
