# retro_os — production roadmap

retro_os is a from-scratch x86_64 hobby operating system with a freestanding Rust kernel,
a C JIT helper, a pure BIOS boot sector (no GRUB), a VESA GUI desktop, a ramdisk filesystem,
and a `.ruapp` userspace app format.

## Current status (v0.2.0)

| Component | State |
|-----------|-------|
| Bootloader | Pure NASM BIOS boot sector: real → protected → long mode, loads kernel + ramdisk from disk |
| Kernel | Freestanding Rust (`#![no_std]`, `#![no_main]`), linked at `0x200000`, entry `_start` |
| Graphics | VESA VBE linear framebuffer (640×480 32bpp) |
| Desktop | Background, taskbar, START button, window frames, window tabs |
| Filesystem | `RUFS` ramdisk located immediately after the kernel image in memory |
| Userspace apps | `.ruapp` binary packages, loaded at `0x30000000`, syscalls via `int 0x80` |
| Build | `build.sh`: boot sector → kernel → `.ruapp` apps → ramdisk → floppy → El Torito ISO |

## What "production" means here

A true production OS needs what this skeleton deliberately does not yet have:

- **Memory management**: physical frame allocator, paging / MMU, kernel heap
- **Preemptive multitasking**: timer (PIT/APIC), context switching, scheduler
- **Drivers**: keyboard (PS/2 or USB), mouse, disk (ATA/NVMe), network, real VGA font rendering
- **Filesystem on disk**: read/write ext2/FAT, block cache
- **ELF userspace loader**: proper ELF parsing, dynamic relocations, CPL 3 user rings
- **Security**: SMAP/SMEP, stack caniels, boundary checks, no arbitrary ring0 syscall entry

These are the next milestones. The current build is a correct, bootable foundation that runs a userspace app and draws a desktop — enough to iterate from.

## Toolchain required to build

```bash
# Rust + bare-metal target
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env
rustup target add x86_64-unknown-none

# ISO / boot tooling (Debian/Ubuntu example)
sudo apt-get install -y nasm gcc xorriso mtools
```

## Build

```bash
./build.sh
```

Artifacts in `dist/`:

| File | Purpose |
|------|---------|
| `dist/boot.bin` | 512-byte BIOS boot sector |
| `dist/kernel.bin` | Flat Rust kernel binary (loaded at 0x200000) |
| `dist/ramdisk.img` | `RUFS` filesystem with `.ruapp` apps |
| `dist/floppy.img` | 1.44 MB floppy image: boot + kernel + ramdisk |
| `dist/retro_os.iso` | El Torito bootable ISO (built with xorriso/mkisofs) |

## Boot

```bash
qemu-system-x86_64 -cdrom dist/retro_os.iso -m 256 -serial stdio
```

Or write `dist/floppy.img` to a USB stick and boot real hardware (BIOS/CSM mode).

## Release process

The GitHub release is tagged (`v0.2.0`) but contains **no ISO binary**, because this
sandbox cannot build one. To attach the ISO:

1. Build locally with `./build.sh` (produces `dist/retro_os.iso`)
2. Upload to the existing release:

```bash
gh release upload v0.2.0 dist/retro_os.iso --repo lsnnmp-byte/retro_os
```

3. Or create a new release that includes the ISO:

```bash
gh release create v1.0.0 dist/retro_os.iso \
  --title "retro_os v1.0.0" \
  --notes "First release with bootable ISO" \
  --repo lsnnmp-byte/retro_os
```

## Repository rules

- **No `.gitignore`** — everything is tracked by design.
- All kernel code is `no_std`, `no_main`, `panic = "abort"`.
- Userspace apps are `.ruapp` packages; see `ruapp_format.md`.

## License

MIT
