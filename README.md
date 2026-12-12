# RetroOS - Ultra-Lightweight Rust Linux Distribution

> **Goal**: The lightest and fastest Linux distribution in the world, built entirely in Rust.

## 🏗️ Architecture

RetroOS consists of three main components:

```
retro_os/
├── retro-wm/       # Wayland Compositor & Desktop Shell
├── retro-pkg/      # Package Manager
├── retro-install/  # ISO Builder & Installer (rustinx-install)
└── build.sh        # Build script
```

## 🖥️ retro-wm - Wayland Compositor

A lightweight, fast Wayland compositor built with **Smithay**:

### Features
- **Window Management**: Tiling + floating, minimize/maximize/close, resizable
- **Taskbar**: App icons, window list, workspace indicator, pinned apps
- **Start Menu (Super key)**: App launcher with search, categories, recent apps
- **System Tray**: WiFi, Bluetooth, Battery, Volume, Notifications, Clock, Power, Settings
- **Animations**: Smooth transitions for windows, menus, workspace switching
- **XWayland Support**: Run X11 applications seamlessly
- **Multi-monitor**: Full output management with per-monitor workspaces

### Keybindings (Super = Windows key)
| Key | Action |
|-----|--------|
| `Super` | Toggle Start Menu |
| `Super + Return` | Terminal |
| `Super + Q` | Close window |
| `Super + F` | Toggle fullscreen |
| `Super + M` | Toggle maximize |
| `Super + N` | Minimize |
| `Super + 1-0` | Switch workspace |
| `Super + Shift + 1-0` | Move window to workspace |
| `Super + Tab` | Last workspace |
| `Super + Left/Right` | Prev/Next workspace |
| `Super + R` | Run dialog |
| `Super + L` | Lock session |

## 📦 retro-pkg - Package Manager

A fast, secure package manager with SAT-based dependency resolution:

### Features
- **Dependency Resolution**: SAT solver (minisat) for conflict-free installs
- **Repositories**: Signed repos with verified packages
- **Sandboxed Builds**: Capsule-based isolation for package building
- **Atomic Transactions**: Install/remove/upgrade with full rollback
- **Parallel Operations**: Multi-threaded downloads and installs
- **Content-Addressable Storage**: Deduplication, integrity verification

### Commands
```bash
# Install packages
retro-pkg install firefox foot nautilus

# Remove packages
retro-pkg remove firefox --cascade

# Update repositories
retro-pkg update

# Upgrade system
retro-pkg upgrade

# Search packages
retro-pkg search "text editor"

# Show package info
retro-pkg info firefox --files --deps

# List installed packages
retro-pkg list --explicit

# Repository management
retro-pkg repo add myrepo https://my.repo.url
retro-pkg repo list

# Build from recipe
retro-pkg build ./retrobuild.toml

# System health check
retro-pkg doctor
```

### Recipe Format (retrobuild.toml)
```toml
pkgname = "my-package"
pkgver = "1.0.0"
pkgrel = 1
pkgdesc = "Description"
url = "https://example.com"
license = ["MIT"]
arch = ["x86_64", "aarch64"]
depends = ["glibc", "openssl"]
makedepends = ["rust", "cargo"]
source = [
    { url = "https://example.com/my-package-1.0.0.tar.gz", extract = true }
]
sha256sums = ["..."]

build = """
    cargo build --release
"""

package = """
    install -Dm755 target/release/my-package "$pkgdir/usr/bin/my-package"
"""
```

## 💿 retro-install (rustinx-install) - Installer

Complete installation solution with ISO creation:

### Features
- **ISO Builder**: UEFI + BIOS, multiple bootloaders, compression
- **Partitioning**: Auto (GPT/MBR), btrfs/ext4/xfs/f2fs/zfs, LUKS2 encryption
- **Bootloaders**: systemd-boot, GRUB, Limine, rEFInd
- **Profiles**: Minimal, Desktop, Developer
- **Graphical Installer**: egui-based GUI (WIP)
- **TUI Installer**: Text-based interface

### Commands
```bash
# Interactive installation
rustinx-install install /dev/sda

# Build ISO
rustinx-install iso --profile desktop --output retro-os.iso

# Partition only
rustinx-install partition /dev/sda --filesystem btrfs --encrypt

# Install bootloader
rustinx-install bootloader /dev/sda --bootloader limine

# Configuration
rustinx-install config show
rustinx-install config edit
```

### Installation Profiles
| Profile | Packages | Desktop |
|---------|----------|---------|
| `minimal` | base, linux, firmware, systemd, networkmanager | ❌ |
| `desktop` | minimal + retro-wm, firefox, foot, nautilus | ✅ retro-wm |
| `developer` | desktop + base-devel, rust, go, python, docker, vscode | ✅ retro-wm |

## 🚀 Quick Start

### Prerequisites
- Rust 1.75+ (stable)
- Linux kernel 6.1+ with DRM/KMS
- mesa, libinput, seatd, dbus
- xorriso, parted, grub, systemd-boot, limine, refind (for installer)

### Build
```bash
# Clone and build
git clone https://github.com/retro-os/retro_os
cd retro_os

# Build all components
./build.sh release

# Or build individually
cargo build --release -p retro-wm
cargo build --release -p retro-pkg
cargo build --release -p retro-install
```

### Run Compositor
```bash
# From TTY (not from existing Wayland/X11 session)
sudo ./target/release/retro-wm
```

### Build ISO
```bash
# Build desktop ISO
./target/release/rustinix-install iso --profile desktop --output retro-os-desktop.iso

# Write to USB
sudo dd if=retro-os-desktop.iso of=/dev/sdX bs=4M status=progress && sync
```

### Install
```bash
# Boot from ISO, then:
sudo rustinx-install install /dev/sda --profile desktop
```

## 🎨 Theming

RetroOS uses a **Catppuccin Mocha**-inspired dark theme by default:

- Background: `#1e1e2e`
- Surface: `#212128`
- Accent: `#4d94d6`
- Text: `#dcdcdc`

Customize via `~/.config/retro-wm/config.toml`.

## 📁 Configuration Files

| Component | Config Path |
|-----------|-------------|
| retro-wm | `~/.config/retro-wm/config.toml` |
| retro-pkg | `~/.config/retro-pkg/config.toml` |
| retro-install | `~/.config/retro-install/config.toml` |

## 🔧 Development

### Project Structure
```
retro_os/
├── Cargo.toml              # Workspace root
├── retro-wm/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs         # Compositor entry point
│       ├── state.rs        # Core state
│       ├── window.rs       # Window management
│       ├── workspace.rs    # Workspace management
│       ├── taskbar.rs      # Taskbar
│       ├── start_menu.rs   # Start menu
│       ├── system_tray.rs  # System tray
│       ├── animation.rs    # Animation system
│       ├── render.rs       # Rendering
│       ├── config.rs       # Configuration
│       ├── shell.rs        # Desktop shell
│       ├── input.rs        # Input handling
│       └── xwayland.rs     # XWayland support
├── retro-pkg/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── types.rs        # Core types
│       ├── database.rs     # SQLite + Sled DB
│       ├── repository.rs   # Repo management
│       ├── resolver.rs     # SAT dependency resolver
│       ├── transaction.rs  # Atomic transactions
│       ├── sandbox.rs      # Build sandbox
│       └── cli/            # CLI commands
└── retro-install/
    ├── Cargo.toml
    └── src/
        ├── main.rs
        ├── config.rs
        ├── iso.rs          # ISO builder
        ├── installer.rs    # Main installer
        ├── partitioning.rs # Disk partitioning
        ├── bootloader.rs   # Bootloader install
        └── cli/            # CLI commands
```

### Running Tests
```bash
cargo test --workspace
```

### Code Style
```bash
cargo fmt --all
cargo clippy --workspace -- -D warnings
```

## 📜 License

MIT OR Apache-2.0

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests and linting
5. Submit a PR

## 🗺️ Roadmap

- [ ] Complete retro-wm compositor with all features
- [ ] Package repository infrastructure
- [ ] Graphical installer (egui)
- [ ] Secure boot support
- [ ] Atomic updates (A/B partitions)
- [ ] Container/flatpak integration
- [ ] ARM64/RISC-V support
- [ ] OSTree-based immutable root

---

**RetroOS** - *Back to the future of computing* 🚀