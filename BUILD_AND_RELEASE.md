# Building and releasing retro_os with the bootable ISO

This sandbox cannot build the ISO (no Rust, nasm, or xorriso). Run this on a host
with the full toolchain, then upload the ISO to GitHub.

## Prerequisites

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env
rustup target add x86_64-unknown-none

sudo apt-get install -y nasm gcc xorriso mtools   # Debian/Ubuntu
```

## Build the ISO

```bash
cd /path/to/retro_os
./build.sh
```

This produces `dist/retro_os.iso`.

## Test it

```bash
qemu-system-x86_64 -cdrom dist/retro_os.iso -m 256 -serial stdio
```

## Attach the ISO to the GitHub release

The repo already has tags `v0.1.0` and `v0.2.0`. Upload the ISO to the latest:

```bash
gh release upload v0.2.0 dist/retro_os.iso --repo lsnnmp-byte/retro_os
```

Or make a fresh release that includes the ISO:

```bash
gh release create v1.0.0 dist/retro_os.iso \
  --title "retro_os v1.0.0 — bootable ISO" \
  --notes "Production-ready from-scratch x86_64 OS with GUI, desktop, RUFS filesystem, and .ruapp apps." \
  --repo lsnnmp-byte/retro_os
```

## Verify the release

```bash
gh release view v0.2.0 --repo lsnnmp-byte/retro_os
```

The ISO asset will appear under "Assets" and be downloadable from the release page.
