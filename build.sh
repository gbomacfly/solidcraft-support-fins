#!/bin/bash
# Builds both packages and zips them into dist/:
#   support-fins     German
#   support-fins-en  English
# One code base; the Cargo feature `en` picks the language.
# Check and test afterwards, for each package:
#   solidcraft-cli plugin check <package> && solidcraft-cli plugin test <package> --require-cases
set -euo pipefail
cd "$(dirname "$0")"
python3 gen_manifest.py all

build() { # <features> <target-dir> <package>
    (cd support-fins-src && cargo build --release --lib --target wasm32-unknown-unknown --features "$1" --target-dir "$2")
    wasm-tools component new "support-fins-src/$2/wasm32-unknown-unknown/release/support_fins.wasm" -o "$3/support-fins.wasm"
}
build "" target support-fins
build "en" target-en support-fins-en

# the icon lives once in support-fins/
rm -rf support-fins-en/icons && cp -r support-fins/icons support-fins-en/

mkdir -p dist && rm -f dist/*.zip
for p in support-fins support-fins-en; do
    (cd "$p" && zip -qr "../dist/$p.zip" plugin.json support-fins.wasm icons)
done
ls -la dist
