//! RetroOS Installer (rustinx-install)
//! 
//! A modern, fast installer for RetroOS with:
//! - ISO image creation (UEFI + BIOS)
//! - Automatic partitioning (btrfs, ext4, LUKS)
//! - Multiple bootloader support (systemd-boot, GRUB, Limine, rEFInd)
//! - Graphical and text-based installers
//! - Network, user, and locale configuration

pub mod bootloader;
pub mod cli;
pub mod config;
pub mod installer;
pub mod iso;
pub mod partitioning;

use anyhow::Result;
use std::path::PathBuf;

pub use config::InstallConfig;
pub use installer::{Installer, InstallResult};
pub use iso::{IsoBuilder, IsoBuildResult, IsoProfile};
pub use partitioning::{Partitioner, PartitionInfo};

/// Initialize the installer
pub fn init(config: InstallConfig) -> Result<InstallerContext> {
    Ok(InstallerContext { config })
}

/// Main installer context
pub struct InstallerContext {
    pub config: InstallConfig,
}

impl InstallerContext {
    /// Build an ISO image
    pub async fn build_iso(&self, output: &PathBuf, profile: Option<String>) -> Result<IsoBuildResult> {
        let mut config = self.config.clone();
        
        if let Some(profile_name) = profile {
            let profile = match profile_name.as_str() {
                "minimal" => IsoProfile::minimal(),
                "desktop" => IsoProfile::desktop(),
                "developer" => IsoProfile::developer(),
                _ => return Err(anyhow::anyhow!("Unknown profile: {}", profile_name)),
            };
            
            config.packages.base_packages = profile.packages;
            config.iso.kernel_params.extend(profile.kernel_params);
        }
        
        let builder = IsoBuilder::new(std::sync::Arc::new(config))?;
        builder.build(output).await
    }
    
    /// Install to disk
    pub async fn install(&mut self, disk: &str) -> Result<InstallResult> {
        let mut installer = Installer::new(std::sync::Arc::new(self.config.clone()), disk)?;
        installer.install().await
    }
    
    /// Partition disk only
    pub async fn partition_disk(&mut self, disk: &str) -> Result<Vec<PartitionInfo>> {
        let mut partitioner = Partitioner::new(std::sync::Arc::new(self.config.clone()), disk)?;
        partitioner.partition().await?;
        Ok(partitioner.partitions)
    }
    
    /// Install bootloader only
    pub async fn install_bootloader(&self, target: &str) -> Result<()> {
        let bootloader = crate::bootloader::BootloaderInstaller::new(
            std::sync::Arc::new(self.config.clone()),
            Path::new("/mnt/retro-install")
        )?;
        bootloader.install().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_config_default() {
        let config = InstallConfig::default();
        assert_eq!(config.iso.label, "RETRO_OS");
        assert!(config.iso.uefi);
        assert!(config.iso.bios);
    }
    
    #[test]
    fn test_iso_profile_minimal() {
        let profile = IsoProfile::minimal();
        assert_eq!(profile.name, "minimal");
        assert!(profile.packages.contains(&"base".to_string()));
    }
    
    #[test]
    fn test_iso_profile_desktop() {
        let profile = IsoProfile::desktop();
        assert_eq!(profile.name, "desktop");
        assert!(profile.desktop.is_some());
    }
}