#!/usr/bin/env bash
# Copyright (c) 2026 Henry Rasenack <info@hitos.org>
# SPDX-License-Identifier: BUSL-1.1
# Part of Hitos. Free to use, also in businesses; selling it or products built on it
# requires a commercial license. Keep this notice. See LICENSE and NOTICE.
# Windows installer: dist/hitos-setup-<version>.exe (and dist/hitos-windows.zip).
# Requires Inno Setup 6 (`iscc` on PATH or in its default folder). Publishes nothing.
set -euo pipefail
cd "$(dirname "$0")/.."
KEEP=1 bash scripts/build-zip.sh >/dev/null
version=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' Cargo.toml)
iscc=$(command -v iscc || command -v ISCC || true)
for d in "/c/Program Files (x86)/Inno Setup 6" "/c/Program Files/Inno Setup 6" "$LOCALAPPDATA/Programs/Inno Setup 6"; do
  [[ -z "$iscc" && -x "$d/ISCC.exe" ]] && iscc="$d/ISCC.exe"
done
[[ -n "$iscc" ]] || { echo "Inno Setup 6 not found (https://jrsoftware.org/isinfo.php)" >&2; exit 1; }
"$iscc" //Q "//DAppVersion=$version" "//DSrc=$(cygpath -w "$PWD/dist/hitos-windows" 2>/dev/null || echo dist/hitos-windows)" \
  "//DOut=$(cygpath -w "$PWD/dist" 2>/dev/null || echo dist)" installer/hitos.iss
rm -rf dist/hitos-windows
ls -la "dist/hitos-setup-$version.exe"
