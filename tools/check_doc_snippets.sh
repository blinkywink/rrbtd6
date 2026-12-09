#!/bin/sh
# Compiles the Rust samples of the website docs for wasm32 (see check_doc_snippets.py).
# Needs a Rust toolchain with the wasm32-unknown-unknown target; scratch dir: $1 or /Volumes/OmData/tmp-doc-snippets.
set -e
cd "$(dirname "$0")/.."
exec python3 -I tools/check_doc_snippets.py "$@"
