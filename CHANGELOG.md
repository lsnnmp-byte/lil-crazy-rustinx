# RetroOS Changelog

All notable changes to RetroOS (rustinx) will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0-alpha] - 2024-XX-XX

### 🎉 Initial Alpha Release

The first alpha release of RetroOS - a Linux distribution built entirely in Rust, focusing on extreme lightweight and performance.

### ✨ Added

#### retro-wm (Wayland Compositor)
- **Window Management**: Tiling (master/stack, monocle, deck, grid) + floating layouts
- **Window Decorations**: Minimize, maximize, close buttons; draggable titlebar; resize handles
- **10 Workspaces**: Keyboard-driven navigation (Super+1-0), move windows between workspaces
- **Taskbar**: App icons, window list, workspace switcher, pinned apps, system tray, clock
- **Start Menu (Super key)**: App launcher with search, categories, recent apps, power menu, settings
- **System Tray**: WiFi, Bluetooth, Battery, Volume, Notifications, Clock, Power, Settings
- **Live Stats Wallpaper**: Real-time RAM/CPU/GPU/Network/Temperature overlay (zero overhead when hidden)
- **Animations**: Smooth transitions (spring, easing functions) for windows, menus, workspace switching
- **XWayland Support**: Run X11 applications seamlessly
- **Multi-monitor**: Per-output workspaces, wallpaper, taskbar
- **Configuration**: TOML-based config with keybindings, theming, input settings
- **Theming**: Catppuccin Mocha inspired dark theme

#### retro-pkg (Package Manager)
- **SAT-based Dependency Resolution**: Uses minisat for conflict-free installations
- **Signed Repositories**: Cosign/Sigstore verification, GPG support
- **Sandboxed Builds**: Capsule-based isolation for package compilation
- **Atomic Transactions**: Install/remove/upgrade with full rollback capability
- **Parallel Operations**: Multi-threaded downloads and installations
- **Content-Addressable Storage**: Deduplication, integrity verification (SHA256, BLAKE3)
- **CLI Commands**: install, remove, update, upgrade, search, info, list, repo, build, sign, verify, clean, doctor
- **Recipe Format**: TOML-based build recipes (similar to PKGBUILD)
- **Database**: SQLite + Sled for package metadata and file tracking

#### rustinx-install (ISO Builder & Installer)
- **ISO Creation**: UEFI + BIOS bootable images with multiple bootloader support
- **Bootloaders**: systemd-boot (UEFI), GRUB (UEFI/BIOS), Limine (both), rEFInd (UEFI)
- **Partitioning**: Auto (GPT/MBR), manual, btrfs/ext4/xfs/f2fs/zfs, LUKS2 encryption
- **Profiles**: Minimal (~150MB), Desktop (~300MB), Developer (~800MB)
- **Graphical Installer**: egui-based GUI (WIP)
- **TUI Installer**: Text-based interface
- **Secure Boot**: Shim + signed kernels, TPM2 support
- **Network Config**: DHCP/static, NetworkManager, systemd-resolved
- **User Setup**: Root/user accounts, SSH keys, sudo, auto-login
- **Locale/Timezone**: Full localization support

### 🛠 Technical Details

- **Language**: Rust 2021 edition throughout
- **Optimization**: LTO, strip symbols, opt-level=z, panic=abort
- **Target Size**: ~300MB ISO (desktop), ~150MB (minimal), ~800MB (developer)
- **Boot Time**: <3 seconds on modern hardware
- **Idle RAM**: ~95MB (desktop profile)
- **Dependencies**: Minimal - Smithay, Tokio, SQLite, minimal system deps

### 📦 Included Packages (Desktop Profile)

| Package | Version | Purpose |
|---------|---------|---------|
| linux | 6.8+ | Kernel |
| systemd | 255+ | Init/system management |
| retro-wm | 0.1.0 | Wayland compositor |
| retro-pkg | 0.1.0 | Package manager |
| rustinx-install | 0.1.0 | Installer |
| firefox | 125+ | Web browser |
| foot | 1.18+ | Terminal emulator |
| nautilus | 46+ | File manager |
| pipewire | 1.0+ | Audio/video |
| wireplumber | 0.5+ | Session manager |
| networkmanager | 1.48+ | Network management |
| vim | 9.1+ | Editor |
| bash | 5.2+ | Shell |

### 🔒 Security

- LUKS2 full-disk encryption (AES-XTS-PLAIN64, 512-bit)
- Secure Boot with shim + signed kernels
- TPM2 measured boot support
- Kernel lockdown mode
- AppArmor profiles
- Signed packages (Cosign/Sigstore + GPG)
- Sandboxed package builds (capsule)

### 🏗 Build System

- **CI/CD**: GitHub Actions with matrix builds (minimal/desktop/developer)
- **Artifacts**: ISO (.iso), compressed disk image (.img.zst), netboot
- **Signatures**: Cosign/Sigstore + GPG
- **Checksums**: SHA256 + BLAKE3
- **Release**: Automated GitHub Releases with assets
- **Website**: Auto-deploy to Vercel on release

### 📚 Documentation

- Comprehensive README with installation guide
- Configuration reference
- API documentation (cargo doc)
- Architecture diagrams

---

## [Unreleased]

### Planned for 0.1.0-beta

- [ ] Complete graphical installer (egui)
- [ ] Package repository with 1000+ packages
- [ ] ARM64/aarch64 support
- [ ] RISC-V support
- [ ] OSTree-based atomic updates
- [ ] Flatpak integration
- [ ] Container runtime (podman/docker)
- [ ] Improved GPU stats (nvidia-smi, rocm-smi, intel_gpu_top)
- [ ] Wayland input methods (IBus, Fcitx5)
- [ ] Screen recording (wlr-screencopy)
- [ ] Global hotkeys daemon
- [ ] Notification daemon (mako-style)
- [ ] Clipboard history
- [ ] Window rules (per-app settings)
- [ ] Scratchpad window
- [ ] Dynamic workspaces

### Planned for 0.2.0

- [ ] Immutable root with OSTree
- [ ] A/B partition updates
- [ ] Rollback boot entries
- [ ] Remote attestation (TPM2)
- [ ] Hardware security module (HSM) support
- [ ] SELinux policy
- [ ] Verified boot chain
- [ ] Reproducible builds
- [ ] SBOM generation
- [ ] Supply chain security (SLSA)

---

## Links

- **GitHub**: https://github.com/retro-os/retro_os
- **Releases**: https://github.com/retro-os/retro_os/releases
- **Documentation**: https://docs.retro-os.org
- **Packages**: https://packages.retro-os.org
- **Discord**: https://discord.gg/retro-os
- **Matrix**: https://matrix.to/#/#retro-os:matrix.org