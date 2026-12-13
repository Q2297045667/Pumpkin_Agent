#!/usr/bin/env bash
# Build the selected Cargo package and stage its verified Pumpkin Wasm component.
set -euo pipefail
source .github/plugin.env

target=wasm32-wasip3
component=$(cargo metadata --locked --no-deps --format-version 1 | jq -er \
    --arg pkg "$CARGO_PACKAGE" --arg target "$target" '
    .target_directory as $dir
    | [.packages[] | select(.name == $pkg) | .targets[] | select(.crate_types | index("cdylib")) | .name]
    | if length == 1 then "\($dir)/\($target)/release/\(.[0]).wasm"
      else error("Expected one cdylib target for Cargo package \($pkg)") end')
cargo fmt --check --package "$CARGO_PACKAGE"
# A plugin's Cargo config may default to Wasm. Run unit tests on the build host.
cargo test --locked --package "$CARGO_PACKAGE" --lib --target "$(rustc --print host-tuple)"
cargo clippy --release --locked --package "$CARGO_PACKAGE" --lib --target "$target" -- -D warnings
cargo build --release --locked --package "$CARGO_PACKAGE" --lib --target "$target"
wasm-tools validate --features all "$component"

wasm-tools component wit --no-docs "$component" | awk '
    /^  import wasi:/ && !/@0\.3\.[0-9]+;$/ {
        print "Expected WASI 0.3 for " $0 > "/dev/stderr"
        exit 1
    }'

# Assemble the complete bundle before replacing the dedicated output directory.
mkdir -p target
stage=$(mktemp -d target/.plugin-build.XXXXXXXX)
trap 'rm -rf -- "$stage"' EXIT
mkdir "$stage/assets"
cp -- "$component" "$stage/assets/$PLUGIN_NAME.wasm"
(cd "$stage/assets" && sha256sum "$PLUGIN_NAME.wasm" > SHA256SUMS)
rm -rf -- target/release-assets
mv -T -- "$stage/assets" target/release-assets
