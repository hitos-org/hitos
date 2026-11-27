#!/usr/bin/env bash
# Copyright (c) 2026 Henry Rasenack <info@hitos.org>
# SPDX-License-Identifier: BUSL-1.1
# Part of Hitos. Free to use, also in businesses; selling it or products built on it
# requires a commercial license. Keep this notice. See LICENSE and NOTICE.
# Compiles the engine to WASM and builds a viewer that recalculates and edits in the browser,
# plus one with a synthetic 10,000-task plan for benchmarking.
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown
cargo build --release -p hitos-wasm --target wasm32-unknown-unknown
cargo build --release -p hitos-cli
mkdir -p dist
cp target/wasm32-unknown-unknown/release/hitos_wasm.wasm dist/hitos.wasm
target/release/hitos export-html examples/reforma-oficina.hitos -o dist/visor.html --wasm dist/hitos.wasm
node scripts/gen-plan.mjs 10000 > dist/plan-10000-tareas.hitos
target/release/hitos export-html dist/plan-10000-tareas.hitos -o dist/visor-10000-tareas.html --wasm dist/hitos.wasm
ls -la dist
