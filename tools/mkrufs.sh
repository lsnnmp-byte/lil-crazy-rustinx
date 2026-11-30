#!/usr/bin/env bash
# tools/mkrufs.sh — build a RUFS ramdisk image from a directory of .ruapp files.
# Usage: mkrufs.sh <apps_dir> <output.img>
#
# Layout:
#   [DirHeader: magic "RUFS", count u32]
#   [FileRecord: name[32], offset u32, size u32] x count
#   [file data ...]
set -euo pipefail

APPS_DIR="$1"
OUT="$2"

TMP="$(mktemp -d)"
HEADER="$TMP/header.bin"
RECORDS="$TMP/records.bin"
DATA="$TMP/data.bin"

count=0
offset=0
: > "$DATA"

# Collect .ruapp files (sorted for determinism)
shopt -s nullglob
files=($(ls "$APPS_DIR"/*.ruapp 2>/dev/null | sort))
shopt -u nullglob

for f in "${files[@]}"; do
  name=$(basename "$f")
  # truncate/pad name to 32 bytes
  name_field=$(printf '%-32.32s' "$name")
  size=$(stat -c%s "$f")
  # append record: name[32] + offset(u32 LE) + size(u32 LE)
  printf '%s' "$name_field" >> "$RECORDS"
  printf '\\x%02x\\x%02x\\x%02x\\x%02x' \
    $((offset & 0xff)) $(((offset>>8)&0xff)) $(((offset>>16)&0xff)) $(((offset>>24)&0xff)) >> "$RECORDS"
  printf '\\x%02x\\x%02x\\x%02x\\x%02x' \
    $((size & 0xff)) $(((size>>8)&0xff)) $(((size>>16)&0xff)) $(((size>>24)&0xff)) >> "$RECORDS"
  cat "$f" >> "$DATA"
  offset=$((offset + size))
  count=$((count + 1))
done

# header: "RUFS" + count u32 LE
{
  printf 'RUFS'
  printf '\\x%02x\\x%02x\\x%02x\\x%02x' \
    $((count & 0xff)) $(((count>>8)&0xff)) $(((count>>16)&0xff)) $(((count>>24)&0xff))
} > "$HEADER"

cat "$HEADER" "$RECORDS" "$DATA" > "$OUT"
rm -rf "$TMP"
echo "wrote $OUT (files=$count bytes=$(stat -c%s "$OUT"))"
