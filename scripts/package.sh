#!/bin/sh
set -eu
version="$1"
target="x86_64-unknown-linux-gnu"
sed -i "0,/^version = \".*\"/s//version = \"${version}\"/" Cargo.toml
cargo build --release -p changeproof-cli
mkdir -p dist
tar czf "dist/changeproof-${target}.tar.gz" -C target/release changeproof
