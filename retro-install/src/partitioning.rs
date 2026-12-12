//! Disk partitioning for RetroOS Installer

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use anyhow::{anyhow, Result};
use nix::unistd::sync;
use tokio::fs;

use crate::config::{InstallConfig, PartitioningConfig, PartitionScheme, FilesystemType, PartitionSpec, PartitionFlag, EncryptionConfig};

/// Disk partitioner
pub struct Partitioner {
    config: Arc<InstallConfig>,
    target_disk: String,
    partitions: Vec<PartitionInfo>,
    partition_table: PartitionTable,
}

#[derive(Debug, Clone)]
pub struct PartitionInfo {
    pub device: String,
    pub partition_number: u32,
    pub start_sector: u64,
    pub end_sector: u64,
    pub size: u64,
    pub filesystem: FilesystemType,
    pub mountpoint: String,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub encrypted: bool,
    pub flags: Vec<PartitionFlag>,
}

#[derive(Debug, Clone)]
pub struct PartitionTable {
    pub scheme: PartitionScheme,
    pub disk_size: u64,
    pub sector_size: u32,
    pub partitions: Vec<PartitionLayout>,
}

#[derive(Debug, Clone)]
pub struct PartitionLayout {
    pub number: u32,
    pub start: u64,
    pub end: u64,
    pub size: u64,
    pub type_code: String,
    pub name: String,
    pub flags: Vec<PartitionFlag>,
    pub filesystem: Option<FilesystemType>,
    pub mountpoint: Option<String>,
    pub label: Option<String>,
    pub encrypted: bool,
}

impl Partitioner {
    pub fn new(config: Arc<InstallConfig>, target_disk: &str) -> Result<Self> {
        let disk_size = Self::get_disk_size(target_disk)?;
        let sector_size = Self::get_sector_size(target_disk)?;
        
        Ok(Self {
            config,
            target_disk: target_disk.to_string(),
            partitions: Vec::new(),
            partition_table: PartitionTable {
                scheme: config.partitioning.scheme,
                disk_size,
                sector_size,
                partitions: Vec::new(),
            },
        })
    }
    
    fn get_disk_size(disk: &str) -> Result<u64> {
        let output = Command::new("blockdev")
            .args(["--getsize64", disk])
            .output()?;
        
        if !output.status.success() {
            return Err(anyhow!("Failed to get disk size"));
        }
        
        let size_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(size_str.parse()?)
    }
    
    fn get_sector_size(disk: &str) -> Result<u32> {
        let output = Command::new("blockdev")
            .args(["--getss", disk])
            .output()?;
        
        if !output.status.success() {
            return Ok(512); // Default
        }
        
        let size_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(size_str.parse()?)
    }
    
    /// Partition the disk according to configuration
    pub async fn partition(&mut self) -> Result<()> {
        tracing::info!("Partitioning disk: {}", self.target_disk);
        
        // Calculate partition layout
        self.calculate_layout()?;
        
        // Wipe existing partition table
        self.wipe_partition_table().await?;
        
        // Create new partition table
        self.create_partition_table().await?;
        
        // Create partitions
        for layout in &self.partition_table.partitions.clone() {
            self.create_partition(layout).await?;
        }
        
        // Format partitions
        for partition in &self.partitions.clone() {
            self.format_partition(&partition).await?;
        }
        
        // Setup encryption if needed
        for partition in &self.partitions.clone() {
            if partition.encrypted {
                self.setup_encryption(&partition).await?;
            }
        }
        
        // Reload partition table
        sync();
        self.reload_partition_table().await?;
        
        // Update UUIDs
        self.update_uuids().await?;
        
        Ok(())
    }
    
    fn calculate_layout(&mut self) -> Result<()> {
        let mut current_sector = 2048; // Start at 1MiB alignment
        let mut partition_num = 1;
        
        // Determine scheme
        let scheme = match self.config.partitioning.scheme {
            PartitionScheme::Auto => {
                // Detect if UEFI
                if Path::new("/sys/firmware/efi").exists() {
                    PartitionScheme::Gpt
                } else {
                    PartitionScheme::Mbr
                }
            }
            s => s,
        };
        
        self.partition_table.scheme = scheme;
        
        match scheme {
            PartitionScheme::Gpt | PartitionScheme::GptBios => {
                self.calculate_gpt_layout(&mut current_sector, &mut partition_num)?;
            }
            PartitionScheme::Mbr => {
                self.calculate_mbr_layout(&mut current_sector, &mut partition_num)?;
            }
        }
        
        Ok(())
    }
    
    fn calculate_gpt_layout(&mut self, current_sector: &mut u64, partition_num: &mut u32) -> Result<()> {
        let sector_size = self.partition_table.sector_size as u64;
        let esp_size_sectors = (self.config.partitioning.esp_size / sector_size) as u64;
        let boot_size_sectors = self.config.partitioning.boot_size
            .map(|s| (s / sector_size) as u64)
            .unwrap_or(0);
        
        // BIOS boot partition (for GPT+BIOS)
        if scheme == PartitionScheme::GptBios {
            let bios_size = 1024 * 1024; // 1MiB
            let bios_sectors = (bios_size / sector_size) as u64;
            
            self.partition_table.partitions.push(PartitionLayout {
                number: *partition_num,
                start: *current_sector,
                end: *current_sector + bios_sectors - 1,
                size: bios_size,
                type_code: "21686148-6449-6E6F-744E-656564454649".to_string(), // BIOS boot
                name: "BIOS_BOOT".to_string(),
                flags: vec![PartitionFlag::Boot],
                filesystem: None,
                mountpoint: None,
                label: None,
                encrypted: false,
            });
            
            *current_sector += bios_sectors;
            *partition_num += 1;
        }
        
        // ESP partition
        self.partition_table.partitions.push(PartitionLayout {
            number: *partition_num,
            start: *current_sector,
            end: *current_sector + esp_size_sectors - 1,
            size: self.config.partitioning.esp_size,
            type_code: "C12A7328-F81F-11D2-BA4B-00A0C93EC93B".to_string(), // ESP
            name: "EFI_SYSTEM".to_string(),
            flags: vec![PartitionFlag::Esp, PartitionFlag::Boot],
            filesystem: Some(FilesystemType::Ext4), // Will be formatted as FAT32
            mountpoint: Some("esp".to_string()),
            label: Some("ESP".to_string()),
            encrypted: false,
        });
        
        *current_sector += esp_size_sectors;
        *partition_num += 1;
        
        // Boot partition (optional)
        if boot_size_sectors > 0 {
            self.partition_table.partitions.push(PartitionLayout {
                number: *partition_num,
                start: *current_sector,
                end: *current_sector + boot_size_sectors - 1,
                size: self.config.partitioning.boot_size.unwrap(),
                type_code: "0FC63DAF-8483-4772-8E79-3D69D8477DE4".to_string(), // Linux filesystem
                name: "BOOT".to_string(),
                flags: vec![PartitionFlag::Boot],
                filesystem: Some(FilesystemType::Ext4),
                mountpoint: Some("/boot".to_string()),
                label: Some("BOOT".to_string()),
                encrypted: false,
            });
            
            *current_sector += boot_size_sectors;
            *partition_num += 1;
        }
        
        // Swap partition
        if let Some(swap_size) = self.config.partitioning.swap_size {
            let swap_sectors = (swap_size / sector_size) as u64;
            self.partition_table.partitions.push(PartitionLayout {
                number: *partition_num,
                start: *current_sector,
                end: *current_sector + swap_sectors - 1,
                size: swap_size,
                type_code: "0657FD6D-A4AB-43C4-84E5-0933C84B4F4F".to_string(), // Linux swap
                name: "SWAP".to_string(),
                flags: vec![PartitionFlag::Swap],
                filesystem: None,
                mountpoint: Some("swap".to_string()),
                label: Some("SWAP".to_string()),
                encrypted: self.config.partitioning.encrypt,
            });
            
            *current_sector += swap_sectors;
            *partition_num += 1;
        }
        
        // Root and other partitions from config
        for spec in &self.config.partitioning.partitions {
            let size = spec.size.unwrap_or_else(|| {
                // Calculate remaining space
                let used: u64 = self.partition_table.partitions.iter().map(|p| p.size).sum();
                self.partition_table.disk_size.saturating_sub(used).saturating_sub(1024*1024) // Leave 1MiB
            });
            
            let size_sectors = (size / sector_size) as u64;
            let fs_type = spec.filesystem.unwrap_or(self.config.partitioning.filesystem);
            
            let type_code = match fs_type {
                FilesystemType::Btrfs | FilesystemType::Ext4 | FilesystemType::Xfs | FilesystemType::F2fs => 
                    "0FC63DAF-8483-4772-8E79-3D69D8477DE4".to_string(), // Linux filesystem
                FilesystemType::Zfs => "6A898CC3-1DD2-11B2-99A6-080020736631".to_string(), // ZFS
            };
            
            self.partition_table.partitions.push(PartitionLayout {
                number: *partition_num,
                start: *current_sector,
                end: *current_sector + size_sectors - 1,
                size,
                type_code,
                name: spec.label.clone().unwrap_or_else(|| spec.mountpoint.replace("/", "").to_uppercase()),
                flags: spec.flags.clone(),
                filesystem: Some(fs_type),
                mountpoint: Some(spec.mountpoint.clone()),
                label: spec.label.clone(),
                encrypted: spec.encrypt || self.config.partitioning.encrypt,
            });
            
            *current_sector += size_sectors;
            *partition_num += 1;
        }
        
        Ok(())
    }
    
    fn calculate_mbr_layout(&mut self, current_sector: &mut u64, partition_num: &mut u32) -> Result<()> {
        // MBR layout - simpler, max 4 primary partitions
        let sector_size = self.partition_table.sector_size as u64;
        
        // For MBR, we typically need: boot/root, maybe home, swap
        // This is a simplified implementation
        
        // Boot/root partition (primary)
        let root_size = self.partition_table.disk_size - 2 * 1024 * 1024 * 1024; // Leave 2GB for swap
        let root_sectors = (root_size / sector_size) as u64;
        
        self.partition_table.partitions.push(PartitionLayout {
            number: *partition_num,
            start: *current_sector,
            end: *current_sector + root_sectors - 1,
            size: root_size,
            type_code: "83".to_string(), // Linux
            name: "ROOT".to_string(),
            flags: vec![PartitionFlag::Boot],
            filesystem: Some(self.config.partitioning.filesystem),
            mountpoint: Some("/".to_string()),
            label: Some("ROOT".to_string()),
            encrypted: self.config.partitioning.encrypt,
        });
        
        *current_sector += root_sectors;
        *partition_num += 1;
        
        // Swap partition (primary)
        let swap_size = 2 * 1024 * 1024 * 1024; // 2GB
        let swap_sectors = (swap_size / sector_size) as u64;
        
        self.partition_table.partitions.push(PartitionLayout {
            number: *partition_num,
            start: *current_sector,
            end: *current_sector + swap_sectors - 1,
            size: swap_size,
            type_code: "82".to_string(), // Linux swap
            name: "SWAP".to_string(),
            flags: vec![PartitionFlag::Swap],
            filesystem: None,
            mountpoint: Some("swap".to_string()),
            label: Some("SWAP".to_string()),
            encrypted: self.config.partitioning.encrypt,
        });
        
        Ok(())
    }
    
    async fn wipe_partition_table(&self) -> Result<()> {
        tracing::info!("Wiping partition table on {}", self.target_disk);
        
        // Wipe first 100MB and last 100MB
        let mut cmd = Command::new("wipefs");
        cmd.args(["-a", &self.target_disk]);
        let output = cmd.output()?;
        if !output.status.success() {
            tracing::warn!("wipefs failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        // Also use dd to wipe
        let mut cmd = Command::new("dd");
        cmd.args(["if=/dev/zero", &format!("of={}", self.target_disk), "bs=1M", "count=100", "conv=fsync"]);
        let _ = cmd.output();
        
        Ok(())
    }
    
    async fn create_partition_table(&self) -> Result<()> {
        tracing::info!("Creating {} partition table", self.partition_table.scheme);
        
        let mut cmd = Command::new("parted");
        cmd.args(["-s", &self.target_disk]);
        
        match self.partition_table.scheme {
            PartitionScheme::Gpt | PartitionScheme::GptBios => {
                cmd.args(["mklabel", "gpt"]);
            }
            PartitionScheme::Mbr => {
                cmd.args(["mklabel", "msdos"]);
            }
        }
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Failed to create partition table: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    async fn create_partition(&mut self, layout: &PartitionLayout) -> Result<()> {
        tracing::info!("Creating partition {} on {}", layout.number, self.target_disk);
        
        let mut cmd = Command::new("parted");
        cmd.args(["-s", &self.target_disk, "mkpart"]);
        
        // Primary/extended/logical
        if self.partition_table.scheme == PartitionScheme::Mbr && layout.number > 4 {
            cmd.arg("logical");
        } else {
            cmd.arg("primary");
        }
        
        // Filesystem type hint
        let fs_hint = match layout.filesystem {
            Some(FilesystemType::Btrfs) => "btrfs",
            Some(FilesystemType::Ext4) => "ext4",
            Some(FilesystemType::Xfs) => "xfs",
            Some(FilesystemType::F2fs) => "f2fs",
            Some(FilesystemType::Zfs) => "zfs",
            None => "",
        };
        if !fs_hint.is_empty() {
            cmd.arg(fs_hint);
        }
        
        // Start and end
        let start_mib = layout.start * self.partition_table.sector_size as u64 / (1024 * 1024);
        let end_mib = (layout.end + 1) * self.partition_table.sector_size as u64 / (1024 * 1024);
        cmd.args([&format!("{}MiB", start_mib), &format!("{}MiB", end_mib)]);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Failed to create partition {}: {}", layout.number, String::from_utf8_lossy(&output.stderr)));
        }
        
        // Set partition flags
        for flag in &layout.flags {
            let mut cmd = Command::new("parted");
            cmd.args(["-s", &self.target_disk, "set", &layout.number.to_string()]);
            
            match flag {
                PartitionFlag::Boot => cmd.arg("boot on"),
                PartitionFlag::Esp => cmd.arg("esp on"),
                PartitionFlag::Swap => cmd.arg("swap on"),
                _ => continue,
            };
            
            let output = cmd.output()?;
            if !output.status.success() {
                tracing::warn!("Failed to set flag {:?}: {}", flag, String::from_utf8_lossy(&output.stderr));
            }
        }
        
        // Set partition name (GPT only)
        if self.partition_table.scheme != PartitionScheme::Mbr && !layout.name.is_empty() {
            let mut cmd = Command::new("parted");
            cmd.args(["-s", &self.target_disk, "name", &layout.number.to_string(), &layout.name]);
            let _ = cmd.output();
        }
        
        // Determine device path
        let device = if self.target_disk.contains("nvme") || self.target_disk.contains("mmcblk") {
            format!("{}p{}", self.target_disk, layout.number)
        } else {
            format!("{}{}", self.target_disk, layout.number)
        };
        
        self.partitions.push(PartitionInfo {
            device,
            partition_number: layout.number,
            start_sector: layout.start,
            end_sector: layout.end,
            size: layout.size,
            filesystem: layout.filesystem.unwrap_or(self.config.partitioning.filesystem),
            mountpoint: layout.mountpoint.clone().unwrap_or_default(),
            label: layout.label.clone(),
            uuid: None,
            encrypted: layout.encrypted,
            flags: layout.flags.clone(),
        });
        
        Ok(())
    }
    
    async fn format_partition(&self, partition: &PartitionInfo) -> Result<()> {
        if partition.mountpoint == "swap" {
            return self.format_swap(partition).await;
        }
        
        if partition.filesystem == FilesystemType::Ext4 && partition.mountpoint == "esp" {
            return self.format_fat32(partition).await;
        }
        
        tracing::info!("Formatting {} as {:?}", partition.device, partition.filesystem);
        
        let mut cmd = match partition.filesystem {
            FilesystemType::Btrfs => Command::new("mkfs.btrfs"),
            FilesystemType::Ext4 => Command::new("mkfs.ext4"),
            FilesystemType::Xfs => Command::new("mkfs.xfs"),
            FilesystemType::F2fs => Command::new("mkfs.f2fs"),
            FilesystemType::Zfs => {
                // ZFS uses zpool create, not mkfs
                return self.format_zfs(partition).await;
            }
        };
        
        if let Some(label) = &partition.label {
            cmd.args(["-L", label]);
        }
        
        // Force
        cmd.arg("-F").arg(&partition.device);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Failed to format {}: {}", partition.device, String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    async fn format_fat32(&self, partition: &PartitionInfo) -> Result<()> {
        tracing::info!("Formatting {} as FAT32 (ESP)", partition.device);
        
        let mut cmd = Command::new("mkfs.fat");
        cmd.args(["-F", "32"]);
        
        if let Some(label) = &partition.label {
            cmd.args(["-n", label]);
        }
        
        cmd.arg(&partition.device);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Failed to format ESP: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    async fn format_swap(&self, partition: &PartitionInfo) -> Result<()> {
        tracing::info!("Formatting {} as swap", partition.device);
        
        let mut cmd = Command::new("mkswap");
        
        if let Some(label) = &partition.label {
            cmd.args(["-L", label]);
        }
        
        cmd.arg(&partition.device);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Failed to format swap: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    async fn format_zfs(&self, partition: &PartitionInfo) -> Result<()> {
        // ZFS pool creation
        let pool_name = partition.label.as_ref().unwrap_or(&"retro".to_string());
        
        let mut cmd = Command::new("zpool");
        cmd.args(["create", "-f", "-o", "ashift=12", "-O", "compression=zstd", "-O", "atime=off"]);
        cmd.args([pool_name, &partition.device]);
        
        let output = cmd.output()?;
        if !output.status.success() {
            return Err(anyhow!("Failed to create ZFS pool: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    async fn setup_encryption(&self, partition: &PartitionInfo) -> Result<()> {
        if partition.mountpoint == "swap" || partition.mountpoint == "esp" {
            return Ok(()); // Don't encrypt swap or ESP
        }
        
        tracing::info!("Setting up LUKS2 encryption on {}", partition.device);
        
        let encryption = &self.config.partitioning.encryption;
        
        // For swap, use random key
        if partition.mountpoint == "swap" {
            let mut cmd = Command::new("cryptsetup");
            cmd.args(["luksFormat", "--type", "luks2", "--cipher", "aes-xts-plain64", "--key-size", "256", "--hash", "sha256", "--use-random", "--batch-mode"]);
            cmd.arg(&partition.device);
            
            let output = cmd.output()?;
            if !output.status.success() {
                return Err(anyhow!("Failed to encrypt swap: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            // Open with random key
            let mut cmd = Command::new("cryptsetup");
            cmd.args(["open", "--type", "luks2", "--key-file", "/dev/urandom", &partition.device, &format!("swap{}", partition.partition_number)]);
            
            let output = cmd.output()?;
            if !output.status.success() {
                return Err(anyhow!("Failed to open encrypted swap: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            // Format swap on decrypted device
            let decrypted = format!("/dev/mapper/swap{}", partition.partition_number);
            let mut cmd = Command::new("mkswap");
            cmd.arg(&decrypted);
            let _ = cmd.output();
            
            return Ok(());
        }
        
        // For root and other partitions, would use user-provided password/keyfile
        // This is a placeholder - real implementation would prompt for password
        tracing::warn!("Encryption setup for {} requires manual intervention", partition.device);
        
        Ok(())
    }
    
    async fn reload_partition_table(&self) -> Result<()> {
        let mut cmd = Command::new("partprobe");
        cmd.arg(&self.target_disk);
        let output = cmd.output()?;
        if !output.status.success() {
            tracing::warn!("partprobe failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        // Also try blockdev
        let mut cmd = Command::new("blockdev");
        cmd.args(["--rereadpt", &self.target_disk]);
        let _ = cmd.output();
        
        Ok(())
    }
    
    async fn update_uuids(&mut self) -> Result<()> {
        for partition in &mut self.partitions {
            if partition.mountpoint == "swap" {
                continue;
            }
            
            let output = Command::new("blkid")
                .args(["-s", "UUID", "-o", "value", &partition.device])
                .output()?;
            
            if output.status.success() {
                let uuid = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !uuid.is_empty() {
                    partition.uuid = Some(uuid);
                }
            }
        }
        
        Ok(())
    }
    
    pub fn get_partition(&self, mountpoint: &str) -> Result<&PartitionInfo> {
        self.partitions.iter()
            .find(|p| p.mountpoint == mountpoint)
            .ok_or_else(|| anyhow!("Partition not found for mountpoint: {}", mountpoint))
    }
}