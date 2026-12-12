//! Install command implementation

use std::sync::Arc;

use anyhow::Result;
use clap::Args;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};

use crate::cli::InstallArgs;
use crate::config::InstallConfig;
use crate::installer::Installer;

pub async fn execute(mut config: InstallConfig, args: InstallArgs) -> Result<()> {
    // Apply CLI overrides to config
    apply_overrides(&mut config, &args)?;
    
    if config.general.dry_run {
        println!("{} Dry run mode - no changes will be made", "⚠".yellow());
    }
    
    println!("{} Starting RetroOS installation to {}", "→".blue(), args.disk);
    
    // Validate target disk
    validate_disk(&args.disk)?;
    
    // Confirm installation
    if config.general.dry_run || !confirm(&format!("Install RetroOS to {}? This will ERASE all data!", args.disk))? {
        println!("Aborted");
        return Ok(());
    }
    
    // Create installer
    let mut installer = Installer::new(Arc::new(config), &args.disk)?;
    
    // Run installation with progress
    let pb = create_progress_bar("Installing system");
    
    let result = installer.install().await?;
    
    pb.finish_with_message("Installation complete");
    
    if result.success {
        println!("{} Installation successful!", "✓".green());
        println!("  Target disk: {}", result.target_disk);
        println!("  Partitions: {}", result.partitions.len());
        println!("  Packages installed: {}", result.installed_packages.len());
        println!();
        println!("You can now reboot into RetroOS!");
    } else {
        println!("{} Installation failed", "✗".red());
    }
    
    Ok(())
}

fn apply_overrides(config: &mut InstallConfig, args: &InstallArgs) -> Result<()> {
    if let Some(profile) = &args.profile {
        // Apply profile
        match profile.as_str() {
            "minimal" => config.packages.extra_packages.clear(),
            "desktop" => {},
            "developer" => {
                config.packages.extra_packages.extend(vec![
                    "base-devel".to_string(),
                    "git".to_string(),
                    "rust".to_string(),
                    "go".to_string(),
                    "python".to_string(),
                    "nodejs".to_string(),
                    "docker".to_string(),
                ]);
            }
            _ => return Err(anyhow::anyhow!("Unknown profile: {}", profile)),
        }
    }
    
    if args.encrypt {
        config.partitioning.encrypt = true;
    }
    
    if let Some(hostname) = &args.hostname {
        config.network.hostname = hostname.clone();
    }
    
    if let Some(username) = &args.username {
        config.users.users.push(crate::config::UserConfig {
            name: username.clone(),
            password: args.password.clone(),
            password_hash: None,
            groups: vec!["wheel".to_string(), "video".to_string(), "audio".to_string()],
            shell: "/bin/bash".to_string(),
            uid: None,
            gid: None,
            home_dir: None,
            create_home: true,
            ssh_keys: vec![],
        });
    }
    
    if let Some(timezone) = &args.timezone {
        config.locale.timezone = timezone.clone();
    }
    
    if let Some(locale) = &args.locale {
        config.locale.locale = locale.clone();
    }
    
    if let Some(keymap) = &args.keymap {
        config.locale.keymap = keymap.clone();
    }
    
    Ok(())
}

fn validate_disk(disk: &str) -> Result<()> {
    let path = std::path::Path::new(disk);
    if !path.exists() {
        return Err(anyhow::anyhow!("Disk not found: {}", disk));
    }
    
    // Check if it's a block device
    let metadata = path.metadata()?;
    if !metadata.file_type().is_block_device() {
        return Err(anyhow::anyhow!("Not a block device: {}", disk));
    }
    
    // Check if mounted
    let output = std::process::Command::new("findmnt")
        .args(["-n", "-o", "TARGET", disk])
        .output()?;
    
    if output.status.success() && !output.stdout.is_empty() {
        return Err(anyhow::anyhow!("Disk has mounted partitions: {}", 
            String::from_utf8_lossy(&output.stdout)));
    }
    
    Ok(())
}

fn confirm(prompt: &str) -> Result<bool> {
    use std::io::{self, Write};
    print!("{} [y/N] ", prompt);
    io::stdout().flush()?;
    
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let input = input.trim().to_lowercase();
    
    Ok(input == "y" || input == "yes")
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