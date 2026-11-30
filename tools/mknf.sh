#!/usr/bin/env bash
# tools/mknf.sh — pack a raw app binary into a .nf package.
# Usage: mknf.sh <input.bin> <app_name> <description> <entry_offset> <output.nf>
set -euo pipefail

IN="$1"
NAME="$2"
DESC="$3"
ENTRY="$4"
OUT="$5"

HDR_SIZE=174
PAYLOAD_SIZE=$(stat -c%s "$IN")
NAME_FIELD=$(printf '%-32.32s' "$NAME")
DESC_FIELD=$(printf '%-64.64s' "$DESC")
REPO_FIELD=$(printf '%-32.32s' "")   # filled by repo adder
CHECKSUM_FIELD=$(printf '%-32.32s' "0000000000000000000000000000000000000000000000000000000000000000")

{
  printf 'NFAP'                      # magic
  printf '\\x01\\x00'              # version = 1 (LE u16)
  printf '\\x%02x\\x%02x\\x%02x\\x%02x' \
    $((ENTRY & 0xff)) $(((ENTRY>>8)&0xff)) $(((ENTRY>>16)&0xff)) $(((ENTRY>>24)&0xff))  # entry_offset u32 LE
  printf '\\x%02x\\x%02x\\x%02x\\x%02x' \
    $((PAYLOAD_SIZE & 0xff)) $(((PAYLOAD_SIZE>>8)&0xff)) $(((PAYLOAD_SIZE>>16)&0xff)) $(((PAYLOAD_SIZE>>24)&0xff))  # payload_size u32 LE
  printf '%s' "$NAME_FIELD"        # name[32]
  printf '%s' "$DESC_FIELD"        # description[64]
  printf '%s' "$REPO_FIELD"        # repo_url[32]
  printf '%s' "$CHECKSUM_FIELD"    # checksum[32]
  cat "$IN"                        # payload
} > "$OUT"

echo "wrote $OUT (header=$HDR_SIZE payload=$PAYLOAD_SIZE)"
