# retro_os

A from-scratch hobby operating system written in **Rust** with a tiny **C JIT** helper, bootable via an ISO image.

## What this is

- A freestanding Rust kernel (`#![no_std]`, `#![no_main]`) for x86_64
- A VGA text-mode driver so the kernel can print to screen
- A GDT/IDT foundation
- A C source file (`c/jit_helper.c`) that implements a minuscule JIT (mmap`-style executable memory + a trampoline the kernel can call) — demonstrating Rust ↔ C ↔ JIT interop
- A GRUB multiboot2 bootloader config so you can build a bootable ISO
- A single `build.sh` that produces the ISO

## Requirements

To actually build the ISO you need these on your host:

```bash
# Rust toolchain + bare-metal target
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env
rustup target add x86_64-unknown-none

# ISO / boot tooling
sudo apt-get install -y grub-common grub-pc-bin xorriso mtools nasm
# (or the equivalent on your distro)
```

Then run:

```bash
./build.sh
```

The script builds the kernel, links it with the C JIT helper, assembles the boot sector, and produces `dist/retro_os.iso`. You can boot it with QEMU:

```bash
qemu-system-x86_64 -cdrom dist/retro_os.iso -m 256 -serial stdio
```

## Repository

There is intentionally **no `.gitignore`** in this project (per request). Everything is tracked.

## License

MIT
