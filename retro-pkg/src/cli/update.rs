//! Update command implementation

use std::sync::Arc;

use anyhow::Result;
use clap::Args;
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};

use crate::cli::UpdateArgs;
use crate::config::Config;
use crate::database::PackageDatabase;
use crate::repository::RepositoryManager;

pub async fn execute(config: Config, args: UpdateArgs) -> Result<()> {
    let db = Arc::new(PackageDatabase::new(&config.general.db_path)?);
    let repo_mgr = Arc::new(RepositoryManager::new(db.clone(), config.general.cache_dir.clone())?);
    
    println!("{} Synchronizing package databases...", "↻".blue());
    
    let result = if args.repos.is_empty() {
        repo_mgr.sync_all().await?
    } else {
        let mut total_added = 0;
        let mut total_updated = 0;
        
        for repo_name in &args.repos {
            if let Some(repo) = db.get_repository(repo_name)? {
                let result = repo_mgr.sync_repository(&repo).await?;
                total_added += result.packages_added;
                total_updated += result.packages_updated;
                println!("  {} {}: {} new, {} updated", "✓".green(), repo_name, result.packages_added, result.packages_updated);
            } else {
                println!("  {} Repository not found: {}", "✗".red(), repo_name);
            }
        }
        
        crate::repository::SyncResult {
            repo: "selected".to_string(),
            success: true,
            packages_added: total_added,
            packages_updated: total_updated,
            packages_removed: 0,
            error: None,
        }
    };
    
    if result.success {
        println!("{} Database sync complete", "✓".green());
        if result.packages_added > 0 || result.packages_updated > 0 {
            println!("  {} new packages, {} updated", result.packages_added, result.packages_updated);
        } else {
            println!("  No changes");
        }
    } else {
        println!("{} Database sync failed", "✗".red());
        if let Some(err) = result.error {
            println!("  Error: {}", err);
        }
    }
    
    Ok(())
}