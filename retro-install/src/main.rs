//! RetroOS Installer (rustinx-install)
//! 
//! Graphical and CLI installer for RetroOS with:
//! - ISO image creation
//! - Partitioning (btrfs, ext4, LUKS)
//! - Bootloader installation (systemd-boot, GRUB, limine)
//! - Network configuration
//! - User setup
//! - Package selection

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::{EnvFilter, fmt};

use retro_install::{
    cli::{self, Cli, Commands},
    config::InstallConfig,
    iso::IsoBuilder,
    installer::Installer,
    partitioning::Partitioner,
    bootloader::BootloaderInstaller,
};

#[tokio::main]
async fn main() -> Result<()> {
    fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .compact()
        .init();

    let cli = Cli::parse();
    let config = InstallConfig::load(&cli.config)?;

    match cli.command {
        Commands::Install(args) => cli::install::execute(config, args).await,
        Commands::Iso(args) => cli::iso::execute(config, args).await,
        Commands::Partition(args) => cli::partition::execute(config, args).await,
        Commands::Bootloader(args) => cli::bootloader::execute(config, args).await,
        Commands::Config(args) => cli::config::execute(config, args).await,
        Commands::Tui => cli::tui::execute(config).await,
        Commands::Gui => cli::gui::execute(config).await,
    }
}