#!/bin/sh
# Builds the Windows program and its installer from Linux: dist/smock-VERSION-windows-x64-setup.exe and .zip
# Needs: mingw-w64, nsis, zip and: rustup target add x86_64-pc-windows-gnu
# Without rustup, SMOCK_WIN_RUSTC can name a compiler that has its library's source; the library is then built along.
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=target/win
t=x86_64-pc-windows-gnu
if [ -n "${SMOCK_WIN_RUSTC:-}" ]; then
    export RUSTC=$SMOCK_WIN_RUSTC RUSTC_BOOTSTRAP=1
    cargo build --release -Zbuild-std=std,panic_abort -Zbuild-std-features= --target $t
else
    cargo build --release --target $t
fi
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
exe=$PWD/target/win/$t/release/smock.exe
n="smock-$v-windows-x64"
rm -rf "dist/$n"; mkdir -p "dist/$n"
cp "$exe" LICENSES.txt "dist/$n/"
rm -f "dist/$n.zip"; (cd dist && zip -qr9 "$n.zip" "$n")
makensis -V2 "-DEXE=$exe" "-DLICENSES=$PWD/LICENSES.txt" "-DOUT=$PWD/dist/$n-setup.exe" "-DVERSION=$v" packaging/windows/smock.nsi
ls -l "dist/$n.zip" "dist/$n-setup.exe"
