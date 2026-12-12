//! Configuration for RetroOS Installer

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Result;
use config::{Config, ConfigError, Environment, File, FileFormat};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallConfig {
    pub general: GeneralConfig,
    pub iso: IsoConfig,
    pub partitioning: PartitioningConfig,
    pub bootloader: BootloaderConfig,
    pub network: NetworkConfig,
    pub users: UsersConfig,
    pub packages: PackagesConfig,
    pub locale: LocaleConfig,
    pub security: SecurityConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub work_dir: PathBuf,
    pub output_dir: PathBuf,
    pub log_level: String,
    pub debug: bool,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IsoConfig {
    pub label: String,
    pub publisher: String,
    pub application: String,
    pub version: String,
    pub compression: IsoCompression,
    pub compression_level: i32,
    pub bootloader: IsoBootloader,
    pub uefi: bool,
    pub bios: bool,
    pub secure_boot: bool,
    pub kernel_params: Vec<String>,
    pub include_docs: bool,
    pub include_src: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IsoCompression {
    None,
    Gzip,
    Xz,
    Zstd,
    Lz4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IsoBootloader {
    SystemdBoot,
    Grub,
    Limine,
    RefInd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitioningConfig {
    pub scheme: PartitionScheme,
    pub filesystem: FilesystemType,
    pub encrypt: bool,
    pub encryption: EncryptionConfig,
    pub partitions: Vec<PartitionSpec>,
    pub btrfs_subvolumes: Vec<BtrfsSubvolume>,
    pub swap_size: Option<u64>, // bytes, None = auto
    pub esp_size: u64, // bytes
    pub boot_size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitionScheme {
    Auto,
    Gpt,
    Mbr,
    GptBios,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilesystemType {
    Btrfs,
    Ext4,
    Xfs,
    F2fs,
    Zfs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionConfig {
    pub cipher: String,
    pub key_size: u32,
    pub hash: String,
    pub iterations: u32,
    pub use_tpm: bool,
    pub tpm_device: Option<String>,
    pub luks2: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionSpec {
    pub mountpoint: String,
    pub size: Option<u64>, // None = remaining space
    pub filesystem: Option<FilesystemType>,
    pub label: Option<String>,
    pub flags: Vec<PartitionFlag>,
    pub encrypt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitionFlag {
    Boot,
    Esp,
    Home,
    Var,
    Tmp,
    Swap,
    Raid,
    Lvm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsSubvolume {
    pub path: String,
    pub mountpoint: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootloaderConfig {
    pub bootloader: BootloaderType,
    pub efi_dir: PathBuf,
    pub timeout: u32,
    pub default_entry: String,
    pub kernel_params: Vec<String>,
    pub grub_theme: Option<PathBuf>,
    pub limine_config: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BootloaderType {
    SystemdBoot,
    Grub,
    Limine,
    RefInd,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub hostname: String,
    pub dhcp: bool,
    pub static_ip: Option<StaticIpConfig>,
    pub dns_servers: Vec<String>,
    pub dns_search: Vec<String>,
    pub ntp_servers: Vec<String>,
    pub firewall: bool,
    pub ssh_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaticIpConfig {
    pub address: String, // CIDR notation
    pub gateway: String,
    pub interface: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsersConfig {
    pub root_password: Option<String>,
    pub root_locked: bool,
    pub users: Vec<UserConfig>,
    pub sudo_group: String,
    pub auto_login: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    pub name: String,
    pub password: Option<String>,
    pub password_hash: Option<String>,
    pub groups: Vec<String>,
    pub shell: String,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
    pub home_dir: Option<PathBuf>,
    pub create_home: bool,
    pub ssh_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackagesConfig {
    pub base_packages: Vec<String>,
    pub kernel: String,
    pub kernel_params: Vec<String>,
    pub extra_packages: Vec<String>,
    pub package_groups: Vec<String>,
    pub exclude_packages: Vec<String>,
    pub aur_helper: Option<String>,
    pub local_repo: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocaleConfig {
    pub locale: String,
    pub keymap: String,
    pub timezone: String,
    pub x11_keymap: Option<String>,
    pub x11_layout: Option<String>,
    pub x11_variant: Option<String>,
    pub x11_options: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub secure_boot: bool,
    pub tpm2: bool,
    pub measured_boot: bool,
    pub lockdown: LockdownMode,
    pub audit: bool,
    pub selinux: bool,
    pub apparmor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LockdownMode {
    None,
    Integrity,
    Confidentiality,
}

impl Default for InstallConfig {
    fn default() -> Self {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-install")
            .expect("Could not determine config directories");
        
        Self {
            general: GeneralConfig {
                work_dir: proj_dirs.cache_dir().join("installer"),
                output_dir: proj_dirs.data_dir().join("iso"),
                log_level: "info".to_string(),
                debug: false,
                dry_run: false,
            },
            iso: IsoConfig {
                label: "RETRO_OS".to_string(),
                publisher: "RetroOS Project".to_string(),
                application: "RetroOS Installer".to_string(),
                version: "0.1.0".to_string(),
                compression: IsoCompression::Zstd,
                compression_level: 3,
                bootloader: IsoBootloader::Limine,
                uefi: true,
                bios: true,
                secure_boot: false,
                kernel_params: vec![
                    "quiet".to_string(),
                    "loglevel=3".to_string(),
                    "rd.udev.log_priority=3".to_string(),
                ],
                include_docs: false,
                include_src: false,
            },
            partitioning: PartitioningConfig {
                scheme: PartitionScheme::Auto,
                filesystem: FilesystemType::Btrfs,
                encrypt: false,
                encryption: EncryptionConfig {
                    cipher: "aes-xts-plain64".to_string(),
                    key_size: 512,
                    hash: "sha256".to_string(),
                    iterations: 100000,
                    use_tpm: false,
                    tpm_device: None,
                    luks2: true,
                },
                partitions: vec![
                    PartitionSpec {
                        mountpoint: "/".to_string(),
                        size: None,
                        filesystem: None,
                        label: Some("retro-root".to_string()),
                        flags: vec![],
                        encrypt: false,
                    },
                ],
                btrfs_subvolumes: vec![
                    BtrfsSubvolume { path: "@".to_string(), mountpoint: "/".to_string(), options: vec!["compress=zstd".to_string(), "noatime".to_string()] },
                    BtrfsSubvolume { path: "@home".to_string(), mountpoint: "/home".to_string(), options: vec!["compress=zstd".to_string(), "noatime".to_string()] },
                    BtrfsSubvolume { path: "@var".to_string(), mountpoint: "/var".to_string(), options: vec!["compress=zstd".to_string(), "noatime".to_string()] },
                    BtrfsSubvolume { path: "@tmp".to_string(), mountpoint: "/tmp".to_string(), options: vec!["compress=zstd".to_string(), "noatime".to_string(), "noexec".to_string()] },
                    BtrfsSubvolume { path: "@snapshots".to_string(), mountpoint: "/.snapshots".to_string(), options: vec!["compress=zstd".to_string(), "noatime".to_string()] },
                    BtrfsSubvolume { path: "@log".to_string(), mountpoint: "/var/log".to_string(), options: vec!["compress=zstd".to_string(), "noatime".to_string()] },
                ],
                swap_size: None,
                esp_size: 1024 * 1024 * 1024, // 1GB
                boot_size: Some(2 * 1024 * 1024 * 1024), // 2GB
            },
            bootloader: BootloaderConfig {
                bootloader: BootloaderType::Limine,
                efi_dir: PathBuf::from("/boot/efi"),
                timeout: 5,
                default_entry: "retro-os".to_string(),
                kernel_params: vec![
                    "quiet".to_string(),
                    "loglevel=3".to_string(),
                    "rd.udev.log_priority=3".to_string(),
                    "mitigations=auto".to_string(),
                ],
                grub_theme: None,
                limine_config: None,
            },
            network: NetworkConfig {
                hostname: "retro-os".to_string(),
                dhcp: true,
                static_ip: None,
                dns_servers: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
                dns_search: vec![],
                ntp_servers: vec!["time.google.com".to_string()],
                firewall: true,
                ssh_enabled: false,
            },
            users: UsersConfig {
                root_password: None,
                root_locked: true,
                users: vec![],
                sudo_group: "wheel".to_string(),
                auto_login: None,
            },
            packages: PackagesConfig {
                base_packages: vec![
                    "base".to_string(),
                    "linux".to_string(),
                    "linux-firmware".to_string(),
                    "systemd".to_string(),
                    "networkmanager".to_string(),
                    "sudo".to_string(),
                    "vim".to_string(),
                    "bash-completion".to_string(),
                ],
                kernel: "linux".to_string(),
                kernel_params: vec![],
                extra_packages: vec![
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
                    "file-roller".to_string(),  // Archive manager
                    "gvfs".to_string(),         // Virtual file systems
                    "gvfs-smb".to_string(),     // Samba support
                    "gvfs-mtp".to_string(),     // MTP support
                    "gvfs-gphoto2".to_string(), // Camera support
                    "udisk2".to_string(),       // Disk management
                    // Text Editors
                    "vim".to_string(),
                    "neovim".to_string(),
                    "gedit".to_string(),
                    // Notes & Productivity
                    "gnome-text-editor".to_string(),
                    "obsidian".to_string(),      // Notes app
                    "joplin".to_string(),        // Alternative notes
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
                    "eog".to_string(),           // Image viewer
                    // Games
                    "gnome-games".to_string(),   // Minigames collection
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
                    "gnome-todo".to_string(),
                    "baobab".to_string(),        // Disk usage analyzer
                    "gnome-system-monitor".to_string(),
                    "gnome-disk-utility".to_string(),
                    "gnome-font-viewer".to_string(),
                    "gnome-screenshot".to_string(),
                    "gnome-terminal".to_string(),
                    // Settings & System
                    "gnome-control-center".to_string(),
                    "gnome-settings-daemon".to_string(),
                    "gnome-keyring".to_string(),
                    "seahorse".to_string(),      // Password manager
                    // Development
                    "code".to_string(),          // VS Code
                    "git".to_string(),
                    "github-cli".to_string(),
                    "docker".to_string(),
                    "podman".to_string(),
                ],
                package_groups: vec!["base".to_string(), "base-devel".to_string(), "gnome".to_string()],
                exclude_packages: vec![],
                aur_helper: Some("paru".to_string()),
                local_repo: None,
            },
            locale: LocaleConfig {
                locale: "en_US.UTF-8".to_string(),
                keymap: "us".to_string(),
                timezone: "UTC".to_string(),
                x11_keymap: Some("us".to_string()),
                x11_layout: None,
                x11_variant: None,
                x11_options: None,
            },
            security: SecurityConfig {
                secure_boot: false,
                tpm2: false,
                measured_boot: false,
                lockdown: LockdownMode::None,
                audit: false,
                selinux: false,
                apparmor: false,
            },
        }
    }
}

impl InstallConfig {
    pub fn load(config_path: &Option<PathBuf>) -> Result<Self> {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-install")
            .expect("Could not determine config directories");
        
        let config_dir = proj_dirs.config_dir();
        std::fs::create_dir_all(config_dir)?;
        
        let default_config_file = config_dir.join("config.toml");
        let config_file = config_path.clone().unwrap_or(default_config_file);
        
        let mut builder = Config::builder()
            .add_source(File::from(config_file).required(false))
            .add_source(Environment::with_prefix("RETRO_INSTALL").separator("__"));
        
        let defaults = Self::default();
        let defaults_toml = toml::to_string(&defaults)?;
        for (key, value) in toml::from_str::<toml::Value>(&defaults_toml)?.as_table().unwrap() {
            builder = builder.set_default(key, value.clone())?;
        }
        
        let config = builder.build()?;
        let mut cfg: InstallConfig = config.try_deserialize()?;
        
        std::fs::create_dir_all(&cfg.general.work_dir)?;
        std::fs::create_dir_all(&cfg.general.output_dir)?;
        
        Ok(cfg)
    }
    
    pub fn save(&self) -> Result<()> {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-install")
            .expect("Could not determine config directories");
        
        let config_file = proj_dirs.config_dir().join("config.toml");
        let toml = toml::to_string_pretty(self)?;
        std::fs::write(config_file, toml)?;
        Ok(())
    }
}