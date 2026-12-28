#!/usr/bin/env bash
# Baut den Client.  ./build.sh  = Linux,  ./build.sh windows  = Windows (auf Linux)
set -euo pipefail
cd "$(dirname "$0")"
[ -d ui/node_modules ] || npm --prefix ui ci
npm --prefix ui run build
mkdir -p dist
# Rust schreibt sonst den eigenen Home-Pfad in die fertigen Programme.
REMAP=(--config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~']")
if [ "${1:-linux}" = windows ]; then
  T=x86_64-pc-windows-gnu
  cargo build --release --locked -p party-chat --target $T --target-dir target/win "${REMAP[@]}"
  mkdir -p dist/windows
  cp target/win/$T/release/party-chat.exe dist/windows/
  # Die Laufzeitbibliothek für WebView2 muss neben der .exe liegen.
  find target/win/$T/release -maxdepth 1 -name WebView2Loader.dll -exec cp {} dist/windows/ \;
  ls -lh dist/windows
else
  cargo build --release --locked -p party-chat "${REMAP[@]}"
  cp target/release/party-chat dist/
  ls -lh dist/party-chat
fi
