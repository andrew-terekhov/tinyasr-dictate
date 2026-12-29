#!/bin/bash
# build.sh arm64|armv7|test|models: in Docker -> out/. For the ARM builds TINYASR_CROSS names an image with Rust, zig and
# cargo-zigbuild. `models` downloads and unpacks the models into models/, which the tests need.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p out
me=$(id -u):$(id -g)
run() { # image, cargo home, commands
  docker run --rm -v "$PWD":/src -v tinyasr-dictate-target-$what:/target -v tinyasr-dictate-registry-$what:$2/registry \
    -e CARGO_TARGET_DIR=/target -e TINYASR_TEST_MODELS -e TINYASR_TEST_RU -w /src "$1" bash -euo pipefail -c "$3
chown $me /src/Cargo.lock; chown -R $me /src/out"
}
zigbuild() { # target, glibc, RUSTFLAGS
  run "${TINYASR_CROSS:?names no image, see the top of build.sh}" /root/.cargo "export RUSTFLAGS='$3'
rustup -q target add $1 2>/dev/null || true
cargo zigbuild --release --locked --target $1.$2 && install -m755 /target/$1/release/tinyasr-dictate out/tinyasr-dictate-$what"
}
what=${1:-}
case $what in
# phones have pages of 16 KB: the segments are laid out for 64
arm64) zigbuild aarch64-unknown-linux-gnu 2.35 '-C link-arg=-Wl,-z,max-page-size=65536' ;;
# tinyasr's 32-bit kernels are NEON
armv7) zigbuild armv7-unknown-linux-gnueabihf 2.35 '-C target-feature=+neon' ;;
test) export TINYASR_TEST_MODELS=/src/models
  if [[ -f samples/ru.wav ]]; then export TINYASR_TEST_RU=/src/samples/ru.wav; fi
  run rust:1-slim /usr/local/cargo "cargo test --locked -- --test-threads=4" ;;
models) mkdir -p models && cd models
  for m in en-ru-uk.tzf silero_vad.onnx tinypar.tpar tinylid.bin; do
    [[ -f $m ]] && continue
    curl -fsSL "https://raw.githubusercontent.com/dkaraush/tinyasr/8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0/models/$m.gz" | gzip -dc >"$m.new"
    mv "$m.new" "$m"
  done ;;
*) sed -n 2,3p "$0" >&2; exit 2 ;;
esac
