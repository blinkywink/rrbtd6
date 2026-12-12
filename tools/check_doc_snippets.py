"""Compiles every Rust sample on the docs pages (website/build_docs.py -> RUST_BLOCKS) for wasm32.

Each sample becomes its own cdylib crate in a scratch workspace that depends on tools/modsdk-rs, so the docs'
Rust cannot drift from the SDK. Usage: python tools/check_doc_snippets.py [scratch dir]   (see the .sh wrapper)
"""
import os
import subprocess
import sys
import tempfile

# (Forward slashes: the path goes into each sample's Cargo.toml, where a backslash is an escape.)
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))).replace("\\", "/")
sys.path.insert(0, os.path.join(ROOT, "website"))
import build_docs  # noqa: E402

scratch = sys.argv[1] if len(sys.argv) > 1 else os.path.join(tempfile.gettempdir(), "rrbtd6-doc-snippets")
blocks = list(dict.fromkeys(build_docs.RUST_BLOCKS))
members = []
for i, src in enumerate(blocks):
    name = f"snip{i:02d}"
    d = os.path.join(scratch, name)
    os.makedirs(os.path.join(d, "src"), exist_ok=True)
    if not src.lstrip().startswith("#![no_std]"):
        src = "#![no_std]\n" + src
    with open(os.path.join(d, "src", "lib.rs"), "w") as f:
        f.write(src + "\n")
    with open(os.path.join(d, "Cargo.toml"), "w") as f:
        f.write(f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n\n[lib]\ncrate-type = ["cdylib"]\n\n'
                f'[dependencies]\nrtd6-mod = {{ path = "{ROOT}/tools/modsdk-rs" }}\n')
    members.append(name)
with open(os.path.join(scratch, "Cargo.toml"), "w") as f:
    f.write("[workspace]\nresolver = \"2\"\nmembers = [" + ", ".join(f'"{m}"' for m in members) + "]\n\n"
            "[profile.dev]\npanic = \"abort\"\n[profile.release]\npanic = \"abort\"\n")
print(f"{len(blocks)} Rust samples in {scratch}")
env = dict(os.environ, CARGO_TARGET_DIR=os.path.join(scratch, "target"))
sys.exit(subprocess.call(["cargo", "build", "--target", "wasm32-unknown-unknown", "--quiet"], cwd=scratch, env=env))
