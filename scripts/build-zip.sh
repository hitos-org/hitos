#!/usr/bin/env bash
# Copyright (c) 2026 Henry Rasenack <info@hitos.org>
# SPDX-License-Identifier: BUSL-1.1
# Part of Hitos. Free to use, also in businesses; selling it or products built on it
# requires a commercial license. Keep this notice. See LICENSE and NOTICE.
# Zip to share the program: hitos.exe, hitos.wasm, the guides and the license.
# Usage: bash scripts/build-zip.sh   →   dist/hitos-windows.zip
# With KEEP=1 the folder dist/hitos-windows is kept (scripts/build-installer.sh uses it).
# The recipient unzips it and double-clicks hitosw.exe (start screen without a console window) or hitos.exe.
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/build-wasm.sh >/dev/null
out=dist/hitos-windows
rm -rf "$out" "$out.zip"
mkdir -p "$out"
cp target/release/hitos.exe target/release/hitosw.exe dist/hitos.wasm "$out/"
cp docs/guia-de-uso.md docs/user-guide.md docs/benutzerhandbuch.md CHANGELOG.md "$out/"
cp LICENSE NOTICE "$out/"
node scripts/third-party.mjs x86_64-pc-windows-msvc "$out/THIRD-PARTY-LICENSES.txt"
if command -v zip >/dev/null; then
  (cd dist && zip -qr hitos-windows.zip hitos-windows)
else
  powershell.exe -NoProfile -Command "Compress-Archive -Path dist/hitos-windows -DestinationPath dist/hitos-windows.zip"
fi
[[ "${KEEP:-}" == 1 ]] || rm -rf "$out"
ls -la dist/hitos-windows.zip
