#!/usr/bin/env bash
# tools/mkruapp.sh — pack a raw app binary into a .ruapp package.
# Usage: mkruapp.sh <input.bin> <app_name> <entry_offset> <output.ruapp>
set -euo pipefail

IN="$1"
NAME="$2"
ENTRY="$3"
OUT="$4"

HDR_SIZE=46
PAYLOAD_SIZE=$(stat -c%s "$IN")
NAME_FIELD=$(printf '%-32.32s' "$NAME")

{
  printf 'RUAP'                      # magic
  printf '\\x01\\x00'              # version = 1 (little-endian u16)
  printf '\\x%02x\\x%02x\\x%02x\\x%02x' \
    $((ENTRY & 0xff)) $(((ENTRY>>8)&0xff)) $(((ENTRY>>16)&0xff)) $(((ENTRY>>24)&0xff))  # entry_offset u32 LE
  printf '\\x%02x\\x%02x\\x%02x\\x%02x' \
    $((PAYLOAD_SIZE & 0xff)) $(((PAYLOAD_SIZE>>8)&0xff)) $(((PAYLOAD_SIZE>>16)&0xff)) $(((PAYLOAD_SIZE>>24)&0xff))  # payload_size u32 LE
  printf '%s' "$NAME_FIELD"        # name[32]
  cat "$IN"                        # payload
} > "$OUT"

echo "wrote $OUT (header=$HDR_SIZE payload=$PAYLOAD_SIZE)"
