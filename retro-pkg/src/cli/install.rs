//! Install command implementation

use std::sync::Arc;

use anyhow::Result;
use clap::Args;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};

use crate::cli::InstallArgs;
use crate::config::Config;
use crate::database::PackageDatabase;
use crate::repository::RepositoryManager;
use crate::resolver::DependencyResolver;
use crate::transaction::TransactionManager;
use crate::types::{PackageId, Transaction, TransactionOp};

pub async fn execute(config: Config, args: InstallArgs) -> Result<()> {
    let db = Arc::new(PackageDatabase::new(&config.general.db_path)?);
    let repo_mgr = Arc::new(RepositoryManager::new(db.clone(), config.general.cache_dir.clone())?);
    let mut tx_mgr = TransactionManager::new(db.clone(), repo_mgr.clone(), config.general.root_dir.clone())?;
    
    // Parse package specifications
    let targets = parse_package_specs(&args.packages)?;
    
    // Resolve dependencies
    let resolver = DependencyResolver::new(db.clone())?;
    let resolution = resolver.resolve_install(&targets)?;
    
    if resolution.to_install.is_empty() && resolution.to_upgrade.is_empty() {
        println!("{} Nothing to do", "✓".green());
        return Ok(());
    }
    
    // Show what will be installed
    print_resolution(&resolution)?;
    
    // Confirm
    if config.output.confirm_transactions && !confirm("Proceed with installation?")? {
        println!("Aborted");
        return Ok(());
    }
    
    // Create transaction
    let mut ops = Vec::new();
    for pkg_id in &resolution.to_install {
        ops.push(TransactionOp::Install { 
            package: pkg_id.clone(), 
            repo: "core".to_string() // Would determine from available repos
        });
    }
    for upgrade in &resolution.to_upgrade {
        ops.push(TransactionOp::Upgrade { 
            from: upgrade.from.clone(), 
            to: upgrade.to.clone(), 
            repo: upgrade.repo.clone() 
        });
    }
    
    let mut tx = Transaction {
        id: uuid::Uuid::new_v4(),
        timestamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),
        operations: ops,
        status: crate::types::TransactionStatus::Pending,
        rollback_data: None,
    };
    
    // Execute with progress
    let pb = if config.output.progress_bar {
        Some(create_progress_bar("Installing packages"))
    } else {
        None
    };
    
    tx = tx_mgr.execute(tx).await?;
    
    if let Some(pb) = pb {
        pb.finish_with_message("Installation complete");
    }
    
    println!("{} Installation successful", "✓".green());
    
    // Show installed packages
    for pkg_id in &resolution.to_install {
        println!("  {} {}", "→".blue(), pkg_id);
    }
    for upgrade in &resolution.to_upgrade {
        println!("  {} {} → {}", "↑".yellow(), upgrade.from, upgrade.to);
    }
    
    Ok(())
}

fn parse_package_specs(specs: &[String]) -> Result<Vec<PackageId>> {
    let mut targets = Vec::new();
    for spec in specs {
        // Try parsing as full package ID first
        if let Ok(pkg_id) = spec.parse::<PackageId>() {
            targets.push(pkg_id);
        } else {
            // Otherwise treat as package name - would need to resolve version
            // For now, just create a basic ID with any version
            // In real implementation, would query repositories
            targets.push(PackageId::new(
                spec.clone(),
                crate::types::Version::parse("0.0.0")?,
                crate::types::Architecture::current(),
                0,
            ));
        }
    }
    Ok(targets)
}

fn print_resolution(resolution: &crate::resolver::Resolution) -> Result<()> {
    if !resolution.to_install.is_empty() {
        println!("{} Packages to install ({}):", "→".blue(), resolution.to_install.len());
        for pkg in &resolution.to_install {
            println!("  {} {}", "•".blue(), pkg);
        }
    }
    
    if !resolution.to_upgrade.is_empty() {
        println!("{} Packages to upgrade ({}):", "↑".yellow(), resolution.to_upgrade.len());
        for upgrade in &resolution.to_upgrade {
            println!("  {} {} → {}", "•".yellow(), upgrade.from, upgrade.to);
        }
    }
    
    if !resolution.to_remove.is_empty() {
        println!("{} Packages to remove ({}):", "✗".red(), resolution.to_remove.len());
        for pkg in &resolution.to_remove {
            println!("  {} {}", "•".red(), pkg);
        }
    }
    
    println!();
    Ok(())
}

fn confirm(prompt: &str) -> Result<bool> {
    use std::io::{self, Write};
    print!("{} [Y/n] ", prompt);
    io::stdout().flush()?;
    
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let input = input.trim().to_lowercase();
    
    Ok(input.is_empty() || input == "y" || input == "yes")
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