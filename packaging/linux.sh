#!/bin/sh
# Builds the Linux package: dist/smock-VERSION-linux-x86_64.tar.gz
set -eu
cd "$(dirname "$0")/.."
cargo build --release
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
n="smock-$v-linux-x86_64"
rm -rf "dist/$n"; mkdir -p "dist/$n"
cp target/release/smock packaging/install.sh packaging/smock.desktop packaging/smock.xml "dist/$n/"
cp assets/icon.svg "dist/$n/smock.svg"
cp LICENSES.txt "dist/$n/" 2>/dev/null || true
tar -C dist -czf "dist/$n.tar.gz" "$n"
ls -l "dist/$n.tar.gz"
