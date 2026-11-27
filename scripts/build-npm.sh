#!/usr/bin/env bash
# Copyright (c) 2026 Henry Rasenack <info@hitos.org>
# SPDX-License-Identifier: BUSL-1.1
# Part of Hitos. Free to use, also in businesses; selling it or products built on it
# requires a commercial license. Keep this notice. See LICENSE and NOTICE.
# Prepares the `hitos` npm package (packages/hitos-js): compiles the engine to WASM and copies
# the .wasm, the schemas and the license next to the wrapper. Publishes nothing.
#   scripts/build-npm.sh          builds and leaves the package ready
#   scripts/build-npm.sh --test   also runs the tests and `npm pack --dry-run`
set -euo pipefail
cd "$(dirname "$0")/.."
PKG=packages/hitos-js
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
cargo build --release -p hitos-wasm --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/hitos_wasm.wasm "$PKG/hitos.wasm"
rm -rf "$PKG/schema" && mkdir -p "$PKG/schema"
cp schema/*.json "$PKG/schema/"
cp LICENSE "$PKG/LICENSE"
cp NOTICE "$PKG/NOTICE"
# The package version follows the Cargo workspace version.
version=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' Cargo.toml)
node -e '
const fs=require("fs"),f=process.argv[1],p=JSON.parse(fs.readFileSync(f,"utf8"));
if(p.version!==process.argv[2]){p.version=process.argv[2];fs.writeFileSync(f,JSON.stringify(p,null,2)+"\n")}
' "$PKG/package.json" "$version"
ls -la "$PKG"
if [[ "${1:-}" == "--test" ]]; then
  # The test compares against the native CLI.
  cargo build --release -p hitos-cli
  (cd "$PKG" && npm test && npm pack --dry-run)
fi
