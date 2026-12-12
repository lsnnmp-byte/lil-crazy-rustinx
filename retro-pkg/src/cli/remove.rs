//! Remove command implementation

use std::sync::Arc;

use anyhow::Result;
use clap::Args;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};

use crate::cli::RemoveArgs;
use crate::config::Config;
use crate::database::PackageDatabase;
use crate::repository::RepositoryManager;
use crate::resolver::DependencyResolver;
use crate::transaction::TransactionManager;
use crate::types::{PackageId, Transaction, TransactionOp};

pub async fn execute(config: Config, args: RemoveArgs) -> Result<()> {
    let db = Arc::new(PackageDatabase::new(&config.general.db_path)?);
    let repo_mgr = Arc::new(RepositoryManager::new(db.clone(), config.general.cache_dir.clone())?);
    let mut tx_mgr = TransactionManager::new(db.clone(), repo_mgr.clone(), config.general.root_dir.clone())?;
    
    // Parse package specs
    let targets = parse_package_specs(&args.packages)?;
    
    // Resolve removal
    let resolver = DependencyResolver::new(db.clone())?;
    let plan = resolver.resolve_remove(&targets, args.cascade)?;
    
    if plan.packages.is_empty() {
        println!("{} Nothing to do", "✓".green());
        return Ok(());
    }
    
    // Show what will be removed
    println!("{} Packages to remove ({})", "✗".red(), plan.packages.len());
    for pkg in &plan.packages {
        println!("  {} {}", "•".red(), pkg);
    }
    println!();
    
    // Confirm
    if config.output.confirm_transactions && !confirm("Proceed with removal?")? {
        println!("Aborted");
        return Ok(());
    }
    
    // Create transaction
    let ops: Vec<TransactionOp> = plan.packages.iter()
        .map(|pkg| TransactionOp::Remove { package: pkg.clone() })
        .collect();
    
    let mut tx = Transaction {
        id: uuid::Uuid::new_v4(),
        timestamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),
        operations: ops,
        status: crate::types::TransactionStatus::Pending,
        rollback_data: None,
    };
    
    // Execute with progress
    let pb = if config.output.progress_bar {
        Some(create_progress_bar("Removing packages"))
    } else {
        None
    };
    
    tx = tx_mgr.execute(tx).await?;
    
    if let Some(pb) = pb {
        pb.finish_with_message("Removal complete");
    }
    
    println!("{} Removal successful", "✓".green());
    
    Ok(())
}

fn parse_package_specs(specs: &[String]) -> Result<Vec<PackageId>> {
    let mut targets = Vec::new();
    for spec in specs {
        if let Ok(pkg_id) = spec.parse::<PackageId>() {
            targets.push(pkg_id);
        } else {
            // Find installed package by name
            let installed = crate::database::PackageDatabase::new(&crate::config::Config::default().general.db_path)?;
            let packages = installed.get_package_by_name(spec)?;
            if let Some(pkg) = packages.first() {
                targets.push(pkg.id.clone());
            } else {
                return Err(anyhow::anyhow!("Package not found: {}", spec));
            }
        }
    }
    Ok(targets)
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