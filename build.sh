#!/usr/bin/env bash
#
# build.sh — Build a bootable retro_os ISO from scratch (no GRUB).
#
#   1. NASM assembles a pure BIOS boot sector (kernel/src/arch/x86_64/boot.asm)
#   2. cargo builds the freestanding Rust kernel (staticlib)
#   3. ld links boot sector + kernel + C JIT helper into a flat kernel binary
#   4. objcopy turns the kernel ELF into a raw binary
#   5. boot.bin + kernel.bin are concatenated into a floppy image
#   6. xorriso wraps the floppy image into an El Torito bootable ISO
#
# Without xorriso/nasm the script still builds the kernel and emits
# dist/kernel.bin + dist/boot.bin so you can finish the image by hand.
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
KDIR="$ROOT/kernel"
DIST="$ROOT/dist"
ARCH="x86_64-unknown-none"

info()  { printf '\033[1;34m[build]\033[0m %s\n' "$*"; }
ok()    { printf '\033[1;32m[ok]\033[0m %s\n' "$*"; }
warn()  { printf '\033[1;33m[warn]\033[0m %s\n' "$*"; }
err()   { printf '\033[1;31m[error]\033[0m %s\n' "$*" >&2; }

have() { command -v "$1" >/dev/null 2>&1; }

mkdir -p "$DIST"

# ---- Rust target ----
if have rustup && ! rustup target list --installed 2>/dev/null | grep -qx "$ARCH"; then
  info "installing rust target $ARCH ..."
  rustup target add "$ARCH"
fi

# ---- 1. C JIT helper ----
if have gcc; then
  info "building C JIT helper ..."
  gcc -ffreestanding -fno-stack-protector -nostdinc -m64 -c -Wall -Wextra -O2 \
      -I"$KDIR/c" "$KDIR/c/jit_helper.c" -o "$DIST/jit_helper.o"
  ok "C JIT helper -> $DIST/jit_helper.o"
else
  warn "gcc missing; skipping C JIT object"
fi

# ---- 2. Rust kernel staticlib ----
if have cargo; then
  info "building Rust kernel (target=$ARCH) ..."
  ( cd "$KDIR" && cargo build --release --target "$ARCH" )
  ok "Rust kernel built"
else
  err "cargo missing; cannot build kernel"
  exit 1
fi

# ---- 3. Link kernel ELF (rust staticlib + jit_helper.o; boot sector is separate) ----
if have ld && have cargo; then
  RUST_LIB="$KDIR/target/$ARCH/release/libretro_os_kernel.a"
  info "linking kernel.elf (base 0x200000) ..."
  ld -n -T "$KDIR/linker.ld" -o "$DIST/kernel.elf" \
      "$RUST_LIB" "${DIST}/jit_helper.o" 2>/dev/null \
  || ld -T "$KDIR/linker.ld" -o "$DIST/kernel.elf" "$RUST_LIB"
  ok "linked -> $DIST/kernel.elf"
else
  warn "ld missing; skipping link"
fi

# ---- 4. objcopy kernel to flat binary ----
if have objcopy && [ -f "$DIST/kernel.elf" ]; then
  info "producing flat kernel.bin ..."
  objcopy -O binary "$DIST/kernel.elf" "$DIST/kernel.bin"
  ok "kernel.bin -> $DIST/kernel.bin"
fi

# ---- 5. assemble boot sector ----
if have nasm; then
  info "assembling boot sector ..."
  nasm -f bin "$KDIR/src/arch/x86_64/boot.asm" -o "$DIST/boot.bin"
  ok "boot.bin -> $DIST/boot.bin"
fi

# ---- 6. floppy image + ISO ----
if [ -f "$DIST/boot.bin" ] && [ -f "$DIST/kernel.bin" ]; then
  info "building floppy image ..."
  cat "$DIST/boot.bin" "$DIST/kernel.bin" > "$DIST/floppy.img"
  # pad to 1.44 MB
  truncate -s 1474560 "$DIST/floppy.img"
  ok "floppy.img -> $DIST/floppy.img"

  if have xorriso; then
    info "building El Torito ISO ..."
    xorriso -as mkisofs -o "$DIST/retro_os.iso" \
      -b boot.bin -no-emul-boot -boot-load-size 4 -boot-info-table \
      "$DIST" 2>/dev/null || \
    xorriso -as mkisofs -o "$DIST/retro_os.iso" -b "$DIST/boot.bin" \
      -no-emul-boot "$DIST" 2>/dev/null || true
    if [ -f "$DIST/retro_os.iso" ]; then
      ok "ISO -> $DIST/retro_os.iso"
      ok "boot: qemu-system-x86_64 -cdrom $DIST/retro_os.iso -m 256 -serial stdio"
    else
      warn "xorriso failed to produce ISO; floppy.img is at $DIST/floppy.img"
    fi
  elif have mkisofs; then
    info "building ISO with mkisofs ..."
    mkisofs -o "$DIST/retro_os.iso" -b boot.bin -no-emul-boot "$DIST" || true
    if [ -f "$DIST/retro_os.iso" ]; then
      ok "ISO -> $DIST/retro_os.iso"
    fi
  else
    warn "no xorriso/mkisofs; ISO not built (floppy.img is at $DIST/floppy.img)"
  fi
fi

ok "done. artifacts in $DIST/"
