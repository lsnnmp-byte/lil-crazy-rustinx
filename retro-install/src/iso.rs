//! ISO image builder for RetroOS

use std::{
    collections::HashMap,
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use anyhow::{anyhow, Result};
use blake3;
use fs_extra::dir::CopyOptions;
use tempfile::TempDir;
use tokio::fs;
use walkdir::WalkDir;

use crate::config::{InstallConfig, IsoConfig, IsoBootloader, IsoCompression};

/// ISO builder for creating bootable RetroOS images
pub struct IsoBuilder {
    config: Arc<InstallConfig>,
    work_dir: PathBuf,
    iso_root: PathBuf,
    boot_dir: PathBuf,
    efi_dir: PathBuf,
}

impl IsoBuilder {
    pub fn new(config: Arc<InstallConfig>) -> Result<Self> {
        let work_dir = config.general.work_dir.join("iso-build");
        let iso_root = work_dir.join("iso-root");
        let boot_dir = iso_root.join("boot");
        let efi_dir = iso_root.join("EFI").join("BOOT");
        
        fs::create_dir_all(&boot_dir)?;
        fs::create_dir_all(&efi_dir)?;
        
        Ok(Self {
            config,
            work_dir,
            iso_root,
            boot_dir,
            efi_dir,
        })
    }
    
    /// Build the complete ISO image
    pub async fn build(&self, output_path: &Path) -> Result<IsoBuildResult> {
        tracing::info!("Building ISO image: {}", output_path.display());
        
        // 1. Copy root filesystem
        self.copy_rootfs().await?;
        
        // 2. Install kernel and initramfs
        self.install_kernel().await?;
        
        // 3. Configure bootloader
        self.setup_bootloader().await?;
        
        // 4. Create bootable ISO
        let iso_path = self.create_iso(output_path).await?;
        
        // 5. Calculate checksums
        let sha256 = self.calculate_sha256(&iso_path).await?;
        let blake3 = self.calculate_blake3(&iso_path).await?;
        
        Ok(IsoBuildResult {
            path: iso_path,
            size: fs::metadata(&iso_path).await?.len(),
            sha256,
            blake3,
            label: self.config.iso.label.clone(),
        })
    }
    
    async fn copy_rootfs(&self) -> Result<()> {
        tracing::info!("Copying root filesystem");
        
        // In a real implementation, this would copy from a rootfs tarball or directory
        // For now, create minimal structure
        let dirs = vec![
            "bin", "boot", "dev", "etc", "home", "lib", "lib64",
            "media", "mnt", "opt", "proc", "root", "run", "sbin",
            "srv", "sys", "tmp", "usr", "var",
        ];
        
        for dir in dirs {
            fs::create_dir_all(self.iso_root.join(dir)).await?;
        }
        
        // Copy installer files
        let installer_dir = self.iso_root.join("usr/lib/retro-install");
        fs::create_dir_all(&installer_dir).await?;
        
        Ok(())
    }
    
    async fn install_kernel(&self) -> Result<()> {
        tracing::info!("Installing kernel and initramfs");
        
        // Copy kernel
        let kernel_src = Path::new("/boot/vmlinuz-linux");
        let kernel_dst = self.boot_dir.join("vmlinuz-retro");
        
        if kernel_src.exists() {
            fs::copy(kernel_src, &kernel_dst).await?;
        } else {
            // Create placeholder for now
            fs::write(&kernel_dst, b"KERNEL_PLACEHOLDER").await?;
        }
        
        // Copy initramfs
        let initrd_src = Path::new("/boot/initramfs-linux.img");
        let initrd_dst = self.boot_dir.join("initramfs-retro.img");
        
        if initrd_src.exists() {
            fs::copy(initrd_src, &initrd_dst).await?;
        } else {
            fs::write(&initrd_dst, b"INITRAMFS_PLACEHOLDER").await?;
        }
        
        // Copy microcode
        for microcode in ["intel-ucode.img", "amd-ucode.img"] {
            let src = Path::new("/boot").join(microcode);
            let dst = self.boot_dir.join(microcode);
            if src.exists() {
                fs::copy(src, dst).await?;
            }
        }
        
        Ok(())
    }
    
    async fn setup_bootloader(&self) -> Result<()> {
        tracing::info!("Setting up bootloader: {:?}", self.config.iso.bootloader);
        
        match self.config.iso.bootloader {
            IsoBootloader::SystemdBoot => self.setup_systemd_boot().await?,
            IsoBootloader::Grub => self.setup_grub().await?,
            IsoBootloader::Limine => self.setup_limine().await?,
            IsoBootloader::RefInd => self.setup_refind().await?,
        }
        
        Ok(())
    }
    
    async fn setup_systemd_boot(&self) -> Result<()> {
        // Install systemd-boot EFI binaries
        let loader_dir = self.efi_dir.join("loader");
        fs::create_dir_all(&loader_dir).await?;
        
        // loader.conf
        let loader_conf = format!(
            "default {}\ntimeout {}\nconsole-mode keep\n",
            self.config.bootloader.default_entry,
            self.config.bootloader.timeout
        );
        fs::write(loader_dir.join("loader.conf"), loader_conf).await?;
        
        // Entry file
        let kernel_params = self.config.iso.kernel_params.join(" ");
        let entry = format!(
            "title RetroOS\nlinux /vmlinuz-retro\ninitrd /initramfs-retro.img\noptions {}",
            kernel_params
        );
        fs::write(loader_dir.join("entries/retro-os.conf"), entry).await?;
        
        // Copy systemd-boot EFI binary
        let systemd_boot_src = Path::new("/usr/lib/systemd/boot/efi/systemd-bootx64.efi");
        if systemd_boot_src.exists() {
            fs::copy(systemd_boot_src, self.efi_dir.join("BOOTX64.EFI")).await?;
        }
        
        Ok(())
    }
    
    async fn setup_grub(&self) -> Result<()> {
        let grub_dir = self.iso_root.join("boot/grub");
        fs::create_dir_all(&grub_dir).await?;
        
        // grub.cfg
        let kernel_params = self.config.iso.kernel_params.join(" ");
        let grub_cfg = format!(
            r#"set timeout={}
set default="{}"

menuentry "RetroOS" {{
    linux /boot/vmlinuz-retro {} 
    initrd /boot/initramfs-retro.img
}}

menuentry "RetoOS (fallback)" {{
    linux /boot/vmlinuz-retro {} initrd=/boot/initramfs-retro-fallback.img
}}
"#,
            self.config.bootloader.timeout,
            self.config.bootloader.default_entry,
            kernel_params,
            kernel_params
        );
        fs::write(grub_dir.join("grub.cfg"), grub_cfg).await?;
        
        // Install GRUB EFI binaries
        // This would use grub-mkimage in reality
        Ok(())
    }
    
    async fn setup_limine(&self) -> Result<()> {
        // limine.cfg
        let kernel_params = self.config.iso.kernel_params.join(" ");
        let limine_cfg = format!(
            r#"TIMEOUT={}
:retro-os
    PROTOCOL=linux
    KERNEL_PATH=boot:/vmlinuz-retro
    INITRD_PATH=boot:/initramfs-retro.img
    CMDLINE="{}"
    
:retro-os-fallback
    PROTOCOL=linux
    KERNEL_PATH=boot:/vmlinuz-retro
    INITRD_PATH=boot:/initramfs-retro-fallback.img
    CMDLINE="{}"
"#,
            self.config.bootloader.timeout * 1000,
            kernel_params,
            kernel_params
        );
        fs::write(self.iso_root.join("limine.cfg"), limine_cfg).await?;
        
        // Copy limine EFI binaries
        let limine_dir = Path::new("/usr/share/limine");
        if limine_dir.exists() {
            fs::copy(limine_dir.join("BOOTX64.EFI"), self.efi_dir.join("BOOTX64.EFI")).await?;
            fs::copy(limine_dir.join("limine.sys"), self.iso_root.join("limine.sys")).await?;
        }
        
        Ok(())
    }
    
    async fn setup_refind(&self) -> Result<()> {
        // refind.conf
        let refind_conf = r#"
timeout 5
default_selection "RetroOS"
scanfor internal,external,optical,manual
dont_scan_dirs +/boot/efi
menuentry "RetroOS" {
    icon /EFI/refind/icons/os_linux.png
    volume "RETRO_OS"
    loader /boot/vmlinuz-retro
    initrd /boot/initramfs-retro.img
    options "quiet loglevel=3"
}
"#;
        fs::write(self.efi_dir.join("refind.conf"), refind_conf).await?;
        
        Ok(())
    }
    
    async fn create_iso(&self, output_path: &Path) -> Result<PathBuf> {
        tracing::info!("Creating ISO image");
        
        // Use xorriso or genisoimage to create ISO
        let mut cmd = Command::new("xorriso");
        cmd.args([
            "-as", "mkisofs",
            "-iso-level", "3",
            "-full-iso9660-filenames",
            "-volid", &self.config.iso.label,
            "-publisher", &self.config.iso.publisher,
            "-appid", &self.config.iso.application,
            "-eltorito-boot", "limine.sys",
            "-eltorito-catalog", "boot.catalog",
            "-no-emul-boot",
            "-boot-load-size", "4",
            "-boot-info-table",
            "--efi-boot", "EFI/BOOT/BOOTX64.EFI",
            "--efi-boot-part", "--efi-boot-image",
            "--protective-msdos-label",
            "-output", output_path.to_str().unwrap(),
            self.iso_root.to_str().unwrap(),
        ]);
        
        // Add compression if specified
        match self.config.iso.compression {
            IsoCompression::Zstd => {
                cmd.args(["-zstd", &self.config.iso.compression_level.to_string()]);
            }
            IsoCompression::Xz => {
                cmd.args(["-xz"]);
            }
            IsoCompression::Gzip => {
                cmd.args(["-gzip"]);
            }
            IsoCompression::Lz4 => {
                cmd.args(["-lz4"]);
            }
            IsoCompression::None => {}
        }
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("ISO creation failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        // Make ISO hybrid bootable (for USB)
        if self.config.iso.bios {
            let mut isohybrid = Command::new("isohybrid");
            isohybrid.args(["--uefi", output_path.to_str().unwrap()]);
            let output = isohybrid.output()?;
            if !output.status.success() {
                tracing::warn!("isohybrid failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }
        
        // Verify ISO
        self.verify_iso(output_path).await?;
        
        Ok(output_path.to_path_buf())
    }
    
    async fn verify_iso(&self, iso_path: &Path) -> Result<()> {
        // Verify ISO can be read
        let mut cmd = Command::new("xorriso");
        cmd.args(["-indev", iso_path.to_str().unwrap(), "-toc"]);
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("ISO verification failed"));
        }
        Ok(())
    }
    
    async fn calculate_sha256(&self, path: &Path) -> Result<String> {
        use sha2::{Sha256, Digest};
        let mut file = fs::File::open(path).await?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 8192];
        
        loop {
            let n = tokio::io::AsyncReadExt::read(&mut file, &mut buffer).await?;
            if n == 0 { break; }
            hasher.update(&buffer[..n]);
        }
        
        Ok(format!("{:x}", hasher.finalize()))
    }
    
    async fn calculate_blake3(&self, path: &Path) -> Result<String> {
        let mut file = fs::File::open(path).await?;
        let mut hasher = blake3::Hasher::new();
        let mut buffer = vec![0u8; 8192];
        
        loop {
            let n = tokio::io::AsyncReadExt::read(&mut file, &mut buffer).await?;
            if n == 0 { break; }
            hasher.update(&buffer[..n]);
        }
        
        Ok(format!("{}", hasher.finalize()))
    }
    
    /// Create a minimal live ISO for testing
    pub async fn build_live_iso(&self, output_path: &Path) -> Result<IsoBuildResult> {
        // Build with live boot parameters
        let mut config = (*self.config).clone();
        config.iso.kernel_params.extend(vec![
            "systemd.show_status=auto".to_string(),
            "rd.systemd.show_status=auto".to_string(),
        ]);
        
        let builder = IsoBuilder::new(Arc::new(config))?;
        builder.build(output_path).await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IsoBuildResult {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    pub blake3: String,
    pub label: String,
}

/// ISO profile for different installation types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IsoProfile {
    pub name: String,
    pub description: String,
    pub packages: Vec<String>,
    pub services: Vec<String>,
    pub kernel_params: Vec<String>,
    pub desktop: Option<String>,
}

impl IsoProfile {
    pub fn minimal() -> Self {
        Self {
            name: "minimal".to_string(),
            description: "Minimal base system".to_string(),
            packages: vec![
                "base".to_string(),
                "linux".to_string(),
                "linux-firmware".to_string(),
                "systemd".to_string(),
                "networkmanager".to_string(),
            ],
            services: vec!["NetworkManager".to_string(), "systemd-resolved".to_string()],
            kernel_params: vec![],
            desktop: None,
        }
    }
    
    pub fn desktop() -> Self {
        Self {
            name: "desktop".to_string(),
            description: "Full desktop environment with Chrome, apps, games & productivity".to_string(),
            packages: vec![
                // Base system
                "base".to_string(),
                "linux".to_string(),
                "linux-firmware".to_string(),
                "systemd".to_string(),
                "networkmanager".to_string(),
                "sudo".to_string(),
                // Core RetroOS
                "retro-wm".to_string(),
                "retro-pkg".to_string(),
                "rustinx-install".to_string(),
                // Web Browsers
                "chromium".to_string(),
                "firefox".to_string(),
                // Terminal & Shell
                "foot".to_string(),
                "fish".to_string(),
                "zsh".to_string(),
                // File Management
                "nautilus".to_string(),
                "thunar".to_string(),
                "file-roller".to_string(),
                "gvfs".to_string(),
                "gvfs-smb".to_string(),
                "gvfs-mtp".to_string(),
                "gvfs-gphoto2".to_string(),
                "udisk2".to_string(),
                // Text Editors
                "vim".to_string(),
                "neovim".to_string(),
                "gedit".to_string(),
                "gnome-text-editor".to_string(),
                // Notes & Productivity
                "obsidian".to_string(),
                "joplin".to_string(),
                "gnome-todo".to_string(),
                // Media
                "mpv".to_string(),
                "vlc".to_string(),
                "gnome-music".to_string(),
                "gnome-videos".to_string(),
                "pipewire".to_string(),
                "wireplumber".to_string(),
                "pavucontrol".to_string(),
                // Graphics
                "gimp".to_string(),
                "inkscape".to_string(),
                "eog".to_string(),
                // Games - Minigames Collection
                "gnome-games".to_string(),
                "gnome-chess".to_string(),
                "gnome-mahjongg".to_string(),
                "gnome-mines".to_string(),
                "gnome-nibbles".to_string(),
                "gnome-robots".to_string(),
                "gnome-sudoku".to_string(),
                "gnome-taquin".to_string(),
                "gnome-tetravex".to_string(),
                "four-in-a-row".to_string(),
                "five-or-more".to_string(),
                "hitori".to_string(),
                "lightsoff".to_string(),
                "quadrapassel".to_string(),
                "swell-foop".to_string(),
                "tali".to_string(),
                // Utilities
                "gnome-calculator".to_string(),
                "gnome-calendar".to_string(),
                "gnome-clocks".to_string(),
                "gnome-weather".to_string(),
                "gnome-maps".to_string(),
                "gnome-contacts".to_string(),
                "baobab".to_string(),
                "gnome-system-monitor".to_string(),
                "gnome-disk-utility".to_string(),
                "gnome-font-viewer".to_string(),
                "gnome-screenshot".to_string(),
                "gnome-terminal".to_string(),
                // Settings & System
                "gnome-control-center".to_string(),
                "gnome-settings-daemon".to_string(),
                "gnome-keyring".to_string(),
                "seahorse".to_string(),
            ],
            services: vec![
                "NetworkManager".to_string(),
                "systemd-resolved".to_string(),
                "pipewire".to_string(),
                "wireplumber".to_string(),
            ],
            kernel_params: vec![],
            desktop: Some("retro-wm".to_string()),
        }
    }
    
    pub fn developer() -> Self {
        let mut profile = Self::desktop();
        profile.name = "developer".to_string();
        profile.description = "Full desktop with development tools, Chrome, games & productivity".to_string();
        profile.packages.extend(vec![
            "base-devel".to_string(),
            "git".to_string(),
            "github-cli".to_string(),
            "rust".to_string(),
            "go".to_string(),
            "python".to_string(),
            "nodejs".to_string(),
            "docker".to_string(),
            "podman".to_string(),
            "code".to_string(),
            "vim".to_string(),
            "neovim".to_string(),
        ]);
        profile.services.extend(vec!["docker".to_string(), "podman".to_string()]);
        profile
    }
    
    pub fn gaming() -> Self {
        let mut profile = Self::desktop();
        profile.name = "gaming".to_string();
        profile.description = "Gaming-focused desktop with Steam, Lutris, Chrome & emulators".to_string();
        profile.packages.extend(vec![
            "steam".to_string(),
            "lutris".to_string(),
            "wine".to_string(),
            "wine-gecko".to_string(),
            "wine-mono".to_string(),
            "gamemode".to_string(),
            "mangohud".to_string(),
            "heroic-games-launcher".to_string(),
            "bottles".to_string(),
            "retroarch".to_string(),
            "pcsx2".to_string(),
            "dolphin-emu".to_string(),
            "ryujinx".to_string(),
        ]);
        profile
    }
}