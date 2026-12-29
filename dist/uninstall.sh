#!/bin/bash
# Removes what install.sh installed. The models stay.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
share=$HOME/.local/share/tinyasr
program=$share/bin/tinyasr-dictate
bin=$HOME/.local/bin
config=$HOME/.config/tinyasr-dictate/config.toml
dictation=${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/defaults/dictation

[[ ! -x $program ]] || "$program" cancel >/dev/null 2>&1 || true

if [[ $(cat "$dictation" 2>/dev/null) == tinyasr ]]; then
  previous=$(cat "$share/previous-dictation" 2>/dev/null || true)
  if [[ -n $previous ]]; then printf '%s\n' "$previous" >"$dictation"; else rm -f "$dictation"; fi
fi
if [[ $(readlink "$bin/tinyasr-dictate" 2>/dev/null) == "$program" ]]; then rm -f "$bin/tinyasr-dictate"; fi
rm -f "$bin/omarchy-dictation-tinyasr" "$HOME/.local/share/applications/tinyasr-dictate.desktop" \
  "$program" "$share/previous-dictation"
rmdir "$share/bin" 2>/dev/null || true
if [[ -f $config ]]; then
  if cmp -s "$config" "$here/config.toml"; then
    rm -f "$config"
    rmdir "${config%/*}" 2>/dev/null || true
  else
    echo "Your settings stay: $config"
  fi
fi
echo "Removed. The models stay in $share/models"
