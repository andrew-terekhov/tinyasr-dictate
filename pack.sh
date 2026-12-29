#!/bin/bash
# pack.sh: out/tinyasr-dictate-arm64 -> out/tinyasr-dictate-aarch64.tar.gz, to install in a home directory without a package.
set -euo pipefail
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
d=$tmp/tinyasr-dictate
mkdir "$d"
cp dist/*.sh data/* README.md LICENSE "$d/"
cp vendor/tinyasr/LICENSE-EXCEPTION.md "$d/"
cp out/tinyasr-dictate-arm64 "$d/tinyasr-dictate"
(cd "$d" && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum >SHA256SUMS)
tar -C "$tmp" --owner=0 --group=0 --sort=name -czf out/tinyasr-dictate-aarch64.tar.gz tinyasr-dictate
ls -l out/tinyasr-dictate-aarch64.tar.gz
