#!/usr/bin/env bash
#
# build.sh — Build a bootable retro_os ISO from scratch (no GRUB).
#
#   1. NASM assembles the pure BIOS boot sector (kernel/src/arch/x86_64/boot.asm)
#   2. cargo builds the freestanding Rust kernel (staticlib, linked at 0x200000)
#   3. ld links kernel.elf; objcopy -> flat kernel.bin
#   4. NASM builds the userspace shell app -> shell.bin -> shell.ruapp (tools/mkruapp.sh)
#   5. tools/mkrufs.sh packs apps/*.ruapp into a RUFS ramdisk image
#   6. boot.bin + kernel.bin + ramdisk.img -> floppy.img
#   7. xorriso/mkisofs -> El Torito bootable ISO (boot sector = boot.bin)
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
KDIR="$ROOT/kernel"
DIST="$ROOT/dist"
APPS_DIR="$ROOT/apps"
TOOLS_DIR="$ROOT/tools"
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

# ---- 1. Boot sector (NASM, raw binary) ----
if have nasm; then
  info "assembling boot sector ..."
  nasm -f bin "$KDIR/src/arch/x86_64/boot.asm" -o "$DIST/boot.bin"
  ok "boot.bin -> $DIST/boot.bin"
else
  err "nasm missing; cannot build boot sector"
  exit 1
fi

# ---- 2. Userspace app (.ruapp) ----
if have nasm && [ -x "$TOOLS_DIR/mkruapp.sh" ]; then
  info "building userspace shell app ..."
  nasm -f bin "$APPS_DIR/shell.asm" -o "$DIST/shell.bin"
  chmod +x "$TOOLS_DIR/mkruapp.sh"
  "$TOOLS_DIR/mkruapp.sh" "$DIST/shell.bin" shell 0 "$DIST/shell.ruapp"
  ok "shell.ruapp -> $DIST/shell.ruapp"
else
  warn "nasm/mkruapp missing; skipping userspace app"
fi

# ---- 3. RUFS ramdisk image ----
RAMDISK="$DIST/ramdisk.img"
if [ -x "$TOOLS_DIR/mkrufs.sh" ] && compgen -G "$DIST/*.ruapp" > /dev/null; then
  chmod +x "$TOOLS_DIR/mkrufs.sh"
  info "packing RUFS ramdisk ..."
  "$TOOLS_DIR/mkrufs.sh" "$DIST" "$RAMDISK"
  ok "ramdisk.img -> $RAMDISK"
else
  warn "no .ruapp files; building empty ramdisk"
  : > "$RAMDISK"
fi

# ---- 4. Rust kernel staticlib ----
if have cargo; then
  info "building Rust kernel (target=$ARCH) ..."
  ( cd "$KDIR" && cargo build --release --target "$ARCH" )
  ok "Rust kernel built"
else
  err "cargo missing; cannot build kernel"
  exit 1
fi

# ---- 5. Link kernel ELF (base 0x200000) ----
if have ld && have cargo; then
  RUST_LIB="$KDIR/target/$ARCH/release/libretro_os_kernel.a"
  info "linking kernel.elf ..."
  ld -n -T "$KDIR/linker.ld" -o "$DIST/kernel.elf" \
      "$RUST_LIB" 2>/dev/null \
  || ld -T "$KDIR/linker.ld" -o "$DIST/kernel.elf" "$RUST_LIB"
  ok "linked -> $DIST/kernel.elf"
else
  warn "ld missing; skipping link"
fi

# ---- 6. Flat kernel.bin ----
if have objcopy && [ -f "$DIST/kernel.elf" ]; then
  info "producing flat kernel.bin ..."
  objcopy -O binary "$DIST/kernel.elf" "$DIST/kernel.bin"
  ok "kernel.bin -> $DIST/kernel.bin"
fi

# ---- 7. Floppy image: boot.bin + kernel.bin + ramdisk.img ----
if [ -f "$DIST/boot.bin" ] && [ -f "$DIST/kernel.bin" ]; then
  info "building floppy image ..."
  cat "$DIST/boot.bin" "$DIST/kernel.bin" "$RAMDISK" > "$DIST/floppy.img"
  truncate -s 1474560 "$DIST/floppy.img"   # 1.44 MB
  ok "floppy.img -> $DIST/floppy.img"

  # ---- 8. El Torito ISO ----
  ISO="$DIST/retro_os.iso"
  if have xorriso; then
    info "building El Torito ISO ..."
    # Build a staging dir so xorriso can embed boot.bin as the boot catalog
    rm -rf "$ROOT/iso_build"
    mkdir -p "$ROOT/iso_build"
    cp "$DIST/boot.bin" "$ROOT/iso_build/boot.bin"
    xorriso -as mkisofs -o "$ISO" \
      -b boot.bin -no-emul-boot -boot-load-size 4 -boot-info-table \
      "$ROOT/iso_build" 2>/dev/null || true
    rm -rf "$ROOT/iso_build"
  elif have mkisofs; then
    info "building ISO with mkisofs ..."
    rm -rf "$ROOT/iso_build"
    mkdir -p "$ROOT/iso_build"
    cp "$DIST/boot.bin" "$ROOT/iso_build/boot.bin"
    mkisofs -o "$ISO" -b boot.bin -no-emul-boot "$ROOT/iso_build" 2>/dev/null || true
    rm -rf "$ROOT/iso_build"
  fi
  if [ -f "$ISO" ]; then
    ok "ISO -> $ISO"
    ok "boot: qemu-system-x86_64 -cdrom $ISO -m 256 -serial stdio"
  else
    warn "no xorriso/mkisofs; ISO not built (floppy.img at $DIST/floppy.img)"
  fi
fi

ok "done. artifacts in $DIST/"
