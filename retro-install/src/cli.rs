//! CLI module for RetroOS Installer

pub mod install;
pub mod iso;
pub mod partition;
pub mod bootloader;
pub mod config;
pub mod tui;
pub mod gui;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::config::InstallConfig;

#[derive(Parser)]
#[command(name = "rustinx-install")]
#[command(about = "RetroOS Installer - ISO builder and graphical installer")]
#[command(version, long_about = None)]
pub struct Cli {
    #[arg(short, long, global = true, help = "Config file path")]
    pub config: Option<PathBuf>,
    
    #[arg(short, long, global = true, help = "Verbose output")]
    pub verbose: bool,
    
    #[arg(short, long, global = true, help = "Quiet output")]
    pub quiet: bool,
    
    #[arg(short, long, global = true, help = "No color output")]
    pub no_color: bool,
    
    #[arg(short, long, global = true, help = "Dry run (no changes)")]
    pub dry_run: bool,
    
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Install RetroOS to disk
    Install(InstallArgs),
    
    /// Build ISO image
    Iso(IsoArgs),
    
    /// Partition disk
    Partition(PartitionArgs),
    
    /// Install/configure bootloader
    Bootloader(BootloaderArgs),
    
    /// Manage configuration
    Config(ConfigArgs),
    
    /// Text-based UI installer
    Tui,
    
    /// Graphical installer (GTK/egui)
    Gui,
}

#[derive(clap::Args)]
pub struct InstallArgs {
    #[arg(help = "Target disk (e.g., /dev/sda)")]
    pub disk: String,
    
    #[arg(short, long, help = "Installation profile")]
    pub profile: Option<String>,
    
    #[arg(long, help = "Skip partitioning (use existing)")]
    pub skip_partition: bool,
    
    #[arg(long, help = "Skip bootloader installation")]
    pub skip_bootloader: bool,
    
    #[arg(long, help = "Encrypt root partition")]
    pub encrypt: bool,
    
    #[arg(long, help = "Encryption password")]
    pub encryption_password: Option<String>,
    
    #[arg(long, help = "Hostname")]
    pub hostname: Option<String>,
    
    #[arg(long, help = "Username")]
    pub username: Option<String>,
    
    #[arg(long, help = "User password")]
    pub password: Option<String>,
    
    #[arg(long, help = "Timezone")]
    pub timezone: Option<String>,
    
    #[arg(long, help = "Locale")]
    pub locale: Option<String>,
    
    #[arg(long, help = "Keymap")]
    pub keymap: Option<String>,
}

#[derive(clap::Args)]
pub struct IsoArgs {
    #[arg(short, long, help = "Output ISO path")]
    pub output: Option<PathBuf>,
    
    #[arg(short, long, help = "ISO profile (minimal, desktop, developer)")]
    pub profile: Option<String>,
    
    #[arg(long, help = "Custom packages to include")]
    pub packages: Vec<String>,
    
    #[arg(long, help = "Compression (none, gzip, xz, zstd, lz4)")]
    pub compression: Option<String>,
    
    #[arg(long, help = "Bootloader (systemd-boot, grub, limine, refind)")]
    pub bootloader: Option<String>,
    
    #[arg(long, help = "Enable UEFI boot")]
    pub uefi: bool,
    
    #[arg(long, help = "Enable BIOS boot")]
    pub bios: bool,
    
    #[arg(long, help = "ISO label")]
    pub label: Option<String>,
}

#[derive(clap::Args)]
pub struct PartitionArgs {
    #[arg(help = "Target disk")]
    pub disk: String,
    
    #[arg(short, long, help = "Partition scheme (auto, gpt, mbr, gpt-bios)")]
    pub scheme: Option<String>,
    
    #[arg(short, long, help = "Filesystem (btrfs, ext4, xfs, f2fs, zfs)")]
    pub filesystem: Option<String>,
    
    #[arg(long, help = "Encrypt partitions")]
    pub encrypt: bool,
    
    #[arg(long, help = "Custom partition layout file")]
    pub layout: Option<PathBuf>,
    
    #[arg(long, help = "Wipe disk without confirmation")]
    pub wipe: bool,
}

#[derive(clap::Args)]
pub struct BootloaderArgs {
    #[arg(help = "Target disk or partition")]
    pub target: String,
    
    #[arg(short, long, help = "Bootloader type (systemd-boot, grub, limine, refind)")]
    pub bootloader: Option<String>,
    
    #[arg(long, help = "EFI directory")]
    pub efi_dir: Option<PathBuf>,
    
    #[arg(long, help = "Kernel parameters")]
    pub kernel_params: Vec<String>,
    
    #[arg(long, help = "Timeout in seconds")]
    pub timeout: Option<u32>,
}

#[derive(clap::Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: ConfigAction,
}

#[derive(Subcommand)]
pub enum ConfigAction {
    /// Show current configuration
    Show,
    
    /// Edit configuration
    Edit,
    
    /// Reset to defaults
    Reset,
    
    /// Validate configuration
    Validate,
    
    /// Export configuration
    Export { path: PathBuf },
    
    /// Import configuration
    Import { path: PathBuf },
}