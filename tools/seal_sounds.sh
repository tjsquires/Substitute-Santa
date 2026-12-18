#!/usr/bin/env bash
# The sounds live in the repo as one encrypted file, sounds.enc, because most
# are licensed recordings (Sonniss) that must not be shared as loose files.
#
#   tools/seal_sounds.sh          sounds/ -> sounds.enc   (after changing sounds)
#   tools/seal_sounds.sh --open   sounds.enc -> sounds/   (CI, or a fresh clone)
#
# The key: $SANTA_SOUNDS_KEY, or ~/.config/hearken/substitute-santa-sounds.key.
# CI has it as the repo secret SANTA_SOUNDS_KEY. A fork has neither, so it
# can't open sounds.enc and plays the built-in placeholder sounds instead.
set -euo pipefail
cd "$(dirname "$0")/.."
KEY="${SANTA_SOUNDS_KEY:-}"
if [ -z "$KEY" ] && [ -f "$HOME/.config/hearken/substitute-santa-sounds.key" ]; then
  KEY="$(cat "$HOME/.config/hearken/substitute-santa-sounds.key")"
fi
if [ -z "$KEY" ]; then
  echo "No sounds key: the game will use its built-in placeholder sounds." >&2
  exit 0
fi
export KEY
if [ "${1:-}" = "--open" ]; then
  openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass env:KEY -in sounds.enc | tar -xzf -
  echo "Opened sounds.enc into sounds/."
else
  COPYFILE_DISABLE=1 tar -czf - --exclude .DS_Store sounds | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:KEY -out sounds.enc
  echo "Sealed sounds/ into sounds.enc ($(du -h sounds.enc | cut -f1))."
fi
