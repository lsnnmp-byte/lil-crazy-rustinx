//! ISO build command implementation

use std::sync::Arc;

use anyhow::Result;
use clap::Args;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};

use crate::cli::IsoArgs;
use crate::config::InstallConfig;
use crate::iso::{IsoBuilder, IsoProfile};

pub async fn execute(mut config: InstallConfig, args: IsoArgs) -> Result<()> {
    // Apply CLI overrides
    apply_overrides(&mut config, &args)?;
    
    // Determine output path
    let output = args.output.unwrap_or_else(|| {
        config.general.output_dir.join(format!("retro-os-{}-{}.iso", 
            config.iso.version, 
            chrono::Local::now().format("%Y%m%d")
        ))
    });
    
    println!("{} Building ISO: {}", "→".blue(), output.display());
    
    // Apply profile
    if let Some(profile_name) = &args.profile {
        apply_profile(&mut config, profile_name);
    }
    
    // Create ISO builder
    let builder = IsoBuilder::new(Arc::new(config))?;
    
    // Build with progress
    let pb = create_progress_bar("Building ISO image");
    
    let result = builder.build(&output).await?;
    
    pb.finish_with_message("ISO build complete");
    
    println!("{} ISO created successfully!", "✓".green());
    println!("  Path: {}", result.path.display());
    println!("  Size: {} MB", result.size / 1024 / 1024);
    println!("  SHA256: {}", result.sha256);
    println!("  BLAKE3: {}", result.blake3);
    println!("  Label: {}", result.label);
    
    Ok(())
}

fn apply_overrides(config: &mut InstallConfig, args: &IsoArgs) -> Result<()> {
    if let Some(compression) = &args.compression {
        config.iso.compression = match compression.as_str() {
            "none" => crate::config::IsoCompression::None,
            "gzip" => crate::config::IsoCompression::Gzip,
            "xz" => crate::config::IsoCompression::Xz,
            "zstd" => crate::config::IsoCompression::Zstd,
            "lz4" => crate::config::IsoCompression::Lz4,
            _ => return Err(anyhow::anyhow!("Unknown compression: {}", compression)),
        };
    }
    
    if let Some(bootloader) = &args.bootloader {
        config.iso.bootloader = match bootloader.as_str() {
            "systemd-boot" => crate::config::IsoBootloader::SystemdBoot,
            "grub" => crate::config::IsoBootloader::Grub,
            "limine" => crate::config::IsoBootloader::Limine,
            "refind" => crate::config::IsoBootloader::RefInd,
            _ => return Err(anyhow::anyhow!("Unknown bootloader: {}", bootloader)),
        };
    }
    
    if args.uefi {
        config.iso.uefi = true;
    }
    
    if args.bios {
        config.iso.bios = true;
    }
    
    if let Some(label) = &args.label {
        config.iso.label = label.clone();
    }
    
    config.packages.extra_packages.extend(args.packages.clone());
    
    Ok(())
}

fn apply_profile(config: &mut InstallConfig, profile_name: &str) {
    let profile = match profile_name {
        "minimal" => IsoProfile::minimal(),
        "desktop" => IsoProfile::desktop(),
        "developer" => IsoProfile::developer(),
        _ => return,
    };
    
    config.packages.base_packages = profile.packages;
    config.packages.extra_packages.clear();
    config.iso.kernel_params.extend(profile.kernel_params);
}

fn create_progress_bar(message: &str) -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    pb.set_style(ProgressStyle::default_spinner()
        .template("{spinner:.green} {msg}")
        .unwrap());
    pb.set_message(message.to_string());
    pb.enable_steady_tick(std::time::Duration::from_millis(100));
    pb
}