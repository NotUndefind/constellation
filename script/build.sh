#!/usr/bin/env bash
# Compile Constellation (.app + .dmg).
set -euo pipefail
cd "$(dirname "$0")/.."
cd apps/desktop
npm install --silent
npx tauri build "$@"
echo "→ target/release/bundle/macos/Constellation.app"
