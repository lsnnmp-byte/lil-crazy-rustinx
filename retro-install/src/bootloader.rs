//! Bootloader installation for RetroOS

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use anyhow::{anyhow, Result};
use tokio::fs;

use crate::config::{BootloaderConfig, BootloaderType, InstallConfig};

/// Bootloader installer
pub struct BootloaderInstaller {
    config: Arc<InstallConfig>,
    target_root: PathBuf,
}

impl BootloaderInstaller {
    pub fn new(config: Arc<InstallConfig>, target_root: &Path) -> Result<Self> {
        Ok(Self {
            config,
            target_root: target_root.to_path_buf(),
        })
    }
    
    /// Install the configured bootloader
    pub async fn install(&self) -> Result<()> {
        tracing::info!("Installing bootloader: {:?}", self.config.bootloader.bootloader);
        
        match self.config.bootloader.bootloader {
            BootloaderType::SystemdBoot => self.install_systemd_boot().await?,
            BootloaderType::Grub => self.install_grub().await?,
            BootloaderType::Limine => self.install_limine().await?,
            BootloaderType::RefInd => self.install_refind().await?,
            BootloaderType::None => {
                tracing::info!("No bootloader installation requested");
                return Ok(());
            }
        }
        
        Ok(())
    }
    
    async fn install_systemd_boot(&self) -> Result<()> {
        tracing::info!("Installing systemd-boot");
        
        // Install to ESP
        let esp_path = self.target_root.join("boot/efi");
        if !esp_path.exists() {
            return Err(anyhow!("ESP not mounted at {}", esp_path.display()));
        }
        
        // Run bootctl install
        let mut cmd = Command::new("bootctl");
        cmd.args(["--path", esp_path.to_str().unwrap(), "install"]);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("bootctl install failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        // Configure loader.conf
        let loader_dir = esp_path.join("loader");
        fs::create_dir_all(&loader_dir).await?;
        
        let loader_conf = format!(
            "default {}\ntimeout {}\nconsole-mode keep\n",
            self.config.bootloader.default_entry,
            self.config.bootloader.timeout
        );
        fs::write(loader_dir.join("loader.conf"), loader_conf).await?;
        
        // Create entry
        let entries_dir = loader_dir.join("entries");
        fs::create_dir_all(&entries_dir).await?;
        
        let kernel_params = self.config.bootloader.kernel_params.join(" ");
        let entry = format!(
            "title RetroOS\nlinux /vmlinuz-retro\ninitrd /initramfs-retro.img\noptions {}",
            kernel_params
        );
        fs::write(entries_dir.join("retro-os.conf"), entry).await?;
        
        // Fallback entry
        let fallback_entry = format!(
            "title RetroOS (fallback)\nlinux /vmlinuz-retro\ninitrd /initramfs-retro-fallback.img\noptions {}",
            kernel_params
        );
        fs::write(entries_dir.join("retro-os-fallback.conf"), fallback_entry).await?;
        
        // Update
        let mut cmd = Command::new("bootctl");
        cmd.args(["--path", esp_path.to_str().unwrap(), "update"]);
        let output = cmd.output()?;
        if !output.status.success() {
            tracing::warn!("bootctl update failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        Ok(())
    }
    
    async fn install_grub(&self) -> Result<()> {
        tracing::info!("Installing GRUB");
        
        // Determine target
        let target = if Path::new("/sys/firmware/efi").exists() {
            "x86_64-efi"
        } else {
            "i386-pc"
        };
        
        let esp_path = self.target_root.join("boot/efi");
        let boot_dir = self.target_root.join("boot/grub");
        
        // Install GRUB
        let mut cmd = Command::new("grub-install");
        cmd.args([
            "--target", target,
            "--efi-directory", esp_path.to_str().unwrap(),
            "--boot-directory", self.target_root.join("boot").to_str().unwrap(),
            "--bootloader-id", "RetroOS",
            "--recheck",
        ]);
        
        // For BIOS, also specify the disk
        if target == "i386-pc" {
            // Would need disk argument
        }
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("grub-install failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        // Generate grub.cfg
        let mut cmd = Command::new("grub-mkconfig");
        cmd.args(["-o", boot_dir.join("grub.cfg").to_str().unwrap()]);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("grub-mkconfig failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        // Apply theme if specified
        if let Some(theme_path) = &self.config.bootloader.grub_theme {
            self.apply_grub_theme(theme_path).await?;
        }
        
        Ok(())
    }
    
    async fn apply_grub_theme(&self, theme_path: &Path) -> Result<()> {
        // Copy theme to boot/grub/themes
        let theme_dest = self.target_root.join("boot/grub/themes/retro");
        fs::create_dir_all(&theme_dest).await?;
        
        let options = fs_extra::dir::CopyOptions::new();
        fs_extra::dir::copy(theme_path, &theme_dest, &options)?;
        
        // Update grub config to use theme
        let grub_cfg = self.target_root.join("boot/grub/grub.cfg");
        let content = fs::read_to_string(&grub_cfg).await?;
        let new_content = content.replace(
            "set default=",
            &format!("set theme={}/theme.txt\nset default=", theme_dest.display())
        );
        fs::write(grub_cfg, new_content).await?;
        
        Ok(())
    }
    
    async fn install_limine(&self) -> Result<()> {
        tracing::info!("Installing Limine");
        
        let esp_path = self.target_root.join("boot/efi");
        let boot_dir = self.target_root.join("boot");
        
        // Install Limine EFI binary
        let limine_src = Path::new("/usr/share/limine");
        if limine_src.exists() {
            fs::copy(limine_src.join("BOOTX64.EFI"), esp_path.join("EFI/BOOT/BOOTX64.EFI")).await?;
            fs::copy(limine_src.join("limine.sys"), boot_dir.join("limine.sys")).await?;
        }
        
        // Create limine.cfg
        let kernel_params = self.config.bootloader.kernel_params.join(" ");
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
    
:retro-os-recovery
    PROTOCOL=linux
    KERNEL_PATH=boot:/vmlinuz-retro
    INITRD_PATH=boot:/initramfs-retro-fallback.img
    CMDLINE="{} single"
"#,
            self.config.bootloader.timeout * 1000,
            kernel_params,
            kernel_params,
            kernel_params
        );
        fs::write(self.target_root.join("limine.cfg"), limine_cfg).await?;
        
        // Install Limine to disk (for BIOS boot)
        let mut cmd = Command::new("limine-deploy");
        cmd.args([self.target_root.to_str().unwrap()]);
        let output = cmd.output()?;
        if !output.status.success() {
            tracing::warn!("limine-deploy failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        Ok(())
    }
    
    async fn install_refind(&self) -> Result<()> {
        tracing::info!("Installing rEFInd");
        
        let esp_path = self.target_root.join("boot/efi");
        
        // Install rEFInd
        let mut cmd = Command::new("refind-install");
        cmd.args([
            "--usedefault", "/usr/share/refind",
            "--alldrivers",
            "--ownhfs", "+",
        ]);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("refind-install failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        // Configure rEFInd
        let refind_conf = esp_path.join("EFI/refind/refind.conf");
        let content = fs::read_to_string(&refind_conf).await.unwrap_or_default();
        
        let new_content = format!(
            r#"{}
timeout {}
default_selection "RetroOS"
scanfor internal,external,optical,manual
dont_scan_dirs +/boot/efi

menuentry "RetroOS" {{
    icon /EFI/refind/icons/os_linux.png
    volume "RETRO_OS"
    loader /boot/vmlinuz-retro
    initrd /boot/initramfs-retro.img
    options "{}"
}}

menuentry "RetroOS (fallback)" {{
    icon /EFI/refind/icons/os_linux.png
    volume "RETRO_OS"
    loader /boot/vmlinuz-retro
    initrd /boot/initramfs-retro-fallback.img
    options "{}"
}}
"#,
            content,
            self.config.bootloader.timeout,
            self.config.bootloader.kernel_params.join(" "),
            self.config.bootloader.kernel_params.join(" ")
        );
        
        fs::write(refind_conf, new_content).await?;
        
        Ok(())
    }
    
    /// Add kernel parameter to bootloader config
    pub async fn add_kernel_param(&self, param: &str) -> Result<()> {
        match self.config.bootloader.bootloader {
            BootloaderType::SystemdBoot => self.add_param_systemd_boot(param).await,
            BootloaderType::Grub => self.add_param_grub(param).await,
            BootloaderType::Limine => self.add_param_limine(param).await,
            BootloaderType::RefInd => self.add_param_refind(param).await,
            BootloaderType::None => Ok(()),
        }
    }
    
    async fn add_param_systemd_boot(&self, param: &str) -> Result<()> {
        let entries_dir = self.target_root.join("boot/efi/loader/entries");
        
        for entry in fs::read_dir(&entries_dir).await? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().map_or(false, |e| e == "conf") {
                let content = fs::read_to_string(&path).await?;
                if content.contains("options ") {
                    let new_content = content.replace(
                        "options ",
                        &format!("options {} ", param)
                    );
                    fs::write(path, new_content).await?;
                }
            }
        }
        
        Ok(())
    }
    
    async fn add_param_grub(&self, param: &str) -> Result<()> {
        let grub_cfg = self.target_root.join("boot/grub/grub.cfg");
        let content = fs::read_to_string(&grub_cfg).await?;
        
        // Add to GRUB_CMDLINE_LINUX_DEFAULT in /etc/default/grub
        let default_grub = self.target_root.join("etc/default/grub");
        if default_grub.exists() {
            let content = fs::read_to_string(&default_grub).await?;
            let new_content = content.replace(
                "GRUB_CMDLINE_LINUX_DEFAULT=\"",
                &format!("GRUB_CMDLINE_LINUX_DEFAULT=\"{} ", param)
            );
            fs::write(default_grub, new_content).await?;
        }
        
        // Regenerate grub.cfg
        let mut cmd = Command::new("grub-mkconfig");
        cmd.args(["-o", grub_cfg.to_str().unwrap()]);
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("grub-mkconfig failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    async fn add_param_limine(&self, param: &str) -> Result<()> {
        let limine_cfg = self.target_root.join("limine.cfg");
        let content = fs::read_to_string(&limine_cfg).await?;
        
        let new_content = content.replace(
            "CMDLINE=\"",
            &format!("CMDLINE=\"{} ", param)
        );
        fs::write(limine_cfg, new_content).await?;
        
        Ok(())
    }
    
    async fn add_param_refind(&self, param: &str) -> Result<()> {
        let refind_conf = self.target_root.join("boot/efi/EFI/refind/refind.conf");
        let content = fs::read_to_string(&refind_conf).await?;
        
        let new_content = content.replace(
            "options \"",
            &format!("options \"{} ", param)
        );
        fs::write(refind_conf, new_content).await?;
        
        Ok(())
    }
    
    /// Verify bootloader installation
    pub async fn verify(&self) -> Result<BootloaderVerifyResult> {
        let mut result = BootloaderVerifyResult {
            bootloader: self.config.bootloader.bootloader,
            efi_installed: false,
            bios_installed: false,
            config_valid: false,
            kernel_found: false,
            initramfs_found: false,
            errors: Vec::new(),
        };
        
        // Check kernel
        result.kernel_found = self.target_root.join("boot/vmlinuz-retro").exists();
        
        // Check initramfs
        result.initramfs_found = self.target_root.join("boot/initramfs-retro.img").exists();
        
        // Check bootloader-specific
        match self.config.bootloader.bootloader {
            BootloaderType::SystemdBoot => {
                result.efi_installed = self.target_root.join("boot/efi/EFI/BOOT/BOOTX64.EFI").exists();
                result.config_valid = self.target_root.join("boot/efi/loader/loader.conf").exists();
            }
            BootloaderType::Grub => {
                result.efi_installed = self.target_root.join("boot/efi/EFI/RetroOS/grubx64.efi").exists();
                result.bios_installed = self.target_root.join("boot/grub/i386-pc/core.img").exists();
                result.config_valid = self.target_root.join("boot/grub/grub.cfg").exists();
            }
            BootloaderType::Limine => {
                result.efi_installed = self.target_root.join("boot/efi/EFI/BOOT/BOOTX64.EFI").exists();
                result.bios_installed = self.target_root.join("boot/limine.sys").exists();
                result.config_valid = self.target_root.join("limine.cfg").exists();
            }
            BootloaderType::RefInd => {
                result.efi_installed = self.target_root.join("boot/efi/EFI/refind/refind_x64.efi").exists();
                result.config_valid = self.target_root.join("boot/efi/EFI/refind/refind.conf").exists();
            }
            BootloaderType::None => {
                result.efi_installed = true;
                result.config_valid = true;
            }
        }
        
        Ok(result)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootloaderVerifyResult {
    pub bootloader: BootloaderType,
    pub efi_installed: bool,
    pub bios_installed: bool,
    pub config_valid: bool,
    pub kernel_found: bool,
    pub initramfs_found: bool,
    pub errors: Vec<String>,
}

impl BootloaderVerifyResult {
    pub fn is_ok(&self) -> bool {
        self.kernel_found 
            && self.initramfs_found 
            && self.config_valid
            && (self.efi_installed || self.bios_installed)
            && self.errors.is_empty()
    }
}