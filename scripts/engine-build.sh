#!/usr/bin/env bash
set -euo pipefail

# Build the browser engine a published page runs: `crates/inspect-engine`
# compiled to WebAssembly, with wasm-bindgen's JavaScript glue, into
# `ui/public/engine/`. Vite copies that directory into the bundle the binary
# embeds, so `allium-inspect --export` can write it beside the page.
#
# The `wasm-bindgen` command must be exactly the version of the `wasm-bindgen`
# crate in Cargo.lock, or the glue it writes does not match the module. The
# matching one is installed under target/tools rather than over whatever is on
# PATH, which other projects may need at their own version.

. "$(dirname "$0")/common.sh"

here="$(cd "$(dirname "$0")/.." && pwd)"
out="$here/ui/public/engine"
tools="$here/target/tools"

version="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' "$here/Cargo.lock")"
[ -n "$version" ] || fail "no wasm-bindgen in Cargo.lock; is crates/inspect-engine a workspace member?"

# One already on PATH at the right version is used as it is.
bindgen="$(command -v wasm-bindgen || true)"
if [ -z "$bindgen" ] || ! "$bindgen" --version 2>/dev/null | grep -qx "wasm-bindgen $version"; then
    bindgen="$tools/bin/wasm-bindgen"
fi
if ! "$bindgen" --version 2>/dev/null | grep -qx "wasm-bindgen $version"; then
    echo "installing wasm-bindgen-cli $version into target/tools (once)"
    cargo install --quiet --locked --root "$tools" wasm-bindgen-cli --version "$version"
fi

(cd "$here" && cargo build --quiet --release --locked -p allium-inspect-engine --target wasm32-unknown-unknown)

rm -rf "$out"
"$bindgen" --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" --out-name inspect_engine \
    "$here/target/wasm32-unknown-unknown/release/inspect_engine.wasm"
# The engine carries allium-parser and the rest of the Rust tree, and a
# published page distributes it: the notice travels with it.
cp "$here/NOTICE" "$out/NOTICE.txt"
echo "engine: $(du -h "$out/inspect_engine_bg.wasm" | cut -f1) in ui/public/engine"
