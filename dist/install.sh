#!/bin/bash
# Installs tinyasr-dictate in the home directory, without root. Safe to run again.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
share=$HOME/.local/share/tinyasr
models=$share/models
program=$share/bin/tinyasr-dictate
bin=$HOME/.local/bin
config=$HOME/.config/tinyasr-dictate/config.toml
desktop=$HOME/.local/share/applications/tinyasr-dictate.desktop
dictation=${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/defaults/dictation
source=https://raw.githubusercontent.com/dkaraush/tinyasr/8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0/models

fail() { echo "Error: $*" >&2; exit 1; }

(( EUID != 0 )) || fail "run it as your own user, without sudo."
[[ $(uname -m) == aarch64 || -n ${TINYASR_ANY_ARCH:-} ]] || fail "this program is for aarch64, and this is $(uname -m)."
(cd "$here" && sha256sum --quiet -c SHA256SUMS) || fail "the archive is damaged, unpack it again."

# checks first, changes later
missing=()
for m in en-ru-uk.tzf silero_vad.onnx tinypar.tpar tinylid.bin; do
  [[ -f $models/$m.gz || -f $models/$m ]] || missing+=("$m.gz")
done
if ((${#missing[@]})); then
  echo "These models are not in $models:" >&2
  printf '  %s\n' "${missing[@]}" >&2
  echo "Nothing was installed. Download them and run install.sh again:" >&2
  echo "  mkdir -p '$models' && cd '$models'" >&2
  printf "  curl -fLO $source/%s\n" "${missing[@]}" >&2
  exit 1
fi

# put MODE SOURCE TARGET: replaces the whole file, so a running program is no obstacle
put() {
  mkdir -p "${3%/*}"
  case $2 in
    *.desktop|*/omarchy-dictation-tinyasr) sed "s|@PROGRAM@|${program//&/\\&}|g" "$2" >"$3.new" ;;
    *) cat "$2" >"$3.new" ;;
  esac
  chmod "$1" "$3.new"
  mv -f "$3.new" "$3"
}
# unpack NAME: beside its .gz; a good file is left alone, a torn one replaced
unpack() {
  [[ -f $models/$1.gz ]] || return 0
  if [[ -f $models/$1 ]] && gzip -dc "$models/$1.gz" | cmp -s - "$models/$1"; then return 0; fi
  echo "Unpacking $1"
  gzip -dc "$models/$1.gz" >"$models/$1.new" || { rm -f "$models/$1.new"; fail "$models/$1.gz is damaged, download it again: $source/$1.gz"; }
  mv -f "$models/$1.new" "$models/$1"
}

[[ ! -x $program ]] || "$program" cancel >/dev/null 2>&1 || true
for m in en-ru-uk.tzf silero_vad.onnx tinypar.tpar tinylid.bin; do unpack "$m"; done
put 755 "$here/tinyasr-dictate" "$program"
mkdir -p "$bin"
ln -sfn "$program" "$bin/tinyasr-dictate"
put 755 "$here/omarchy-dictation-tinyasr" "$bin/omarchy-dictation-tinyasr"
put 644 "$here/tinyasr-dictate.desktop" "$desktop"
if [[ -e $config ]]; then
  echo "Your settings stay as they are: $config"
else
  put 644 "$here/config.toml" "$config"
fi

if command -v omarchy-dictation-use >/dev/null; then
  previous=$(cat "$dictation" 2>/dev/null || true)
  if [[ $previous != tinyasr ]]; then
    # uninstall.sh goes back to it
    printf '%s' "$previous" >"$share/previous-dictation"
    PATH=$bin:$PATH omarchy-dictation-use tinyasr
  fi
else
  echo "There is no omarchy-dictation-use here: Omarchy's dictation engine was not chosen." >&2
fi

echo "Done. Try: tinyasr-dictate type-test, then tinyasr-dictate toggle."
