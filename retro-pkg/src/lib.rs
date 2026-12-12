//! RetroOS Package Manager (retro-pkg)
//! 
//! A fast, secure, dependency-resolving package manager written in Rust.
//! Features:
//! - SAT-based dependency resolution
//! - Signed repositories with verified packages
//! - Sandboxed builds with capsule
//! - Atomic transactions with rollback
//! - Parallel downloads and installs
//! - Content-addressable storage

pub mod cli;
pub mod config;
pub mod database;
pub mod repository;
pub mod resolver;
pub mod sandbox;
pub mod transaction;
pub mod types;

use anyhow::Result;
use std::path::PathBuf;

pub use config::Config;
pub use database::PackageDatabase;
pub use repository::RepositoryManager;
pub use resolver::DependencyResolver;
pub use sandbox::BuildSandbox;
pub use transaction::TransactionManager;
pub use types::{Package, PackageId, Repository, Transaction, Version, Architecture};

/// Initialize the package manager
pub fn init(config: Config) -> Result<PackageManager> {
    let db = std::sync::Arc::new(PackageDatabase::new(&config.general.db_path)?);
    let repo_mgr = std::sync::Arc::new(RepositoryManager::new(db.clone(), config.general.cache_dir.clone())?);
    let tx_mgr = TransactionManager::new(db.clone(), repo_mgr.clone(), config.general.root_dir.clone())?;
    
    Ok(PackageManager {
        config,
        db,
        repo_mgr,
        tx_mgr,
    })
}

/// Main package manager handle
pub struct PackageManager {
    pub config: Config,
    pub db: std::sync::Arc<PackageDatabase>,
    pub repo_mgr: std::sync::Arc<RepositoryManager>,
    pub tx_mgr: TransactionManager,
}

impl PackageManager {
    /// Install packages
    pub async fn install(&mut self, packages: &[PackageId], as_deps: bool) -> Result<()> {
        let resolver = DependencyResolver::new(self.db.clone())?;
        let resolution = resolver.resolve_install(packages)?;
        
        let mut ops = Vec::new();
        for pkg_id in &resolution.to_install {
            ops.push(crate::types::TransactionOp::Install { 
                package: pkg_id.clone(), 
                repo: "core".to_string() 
            });
        }
        for upgrade in &resolution.to_upgrade {
            ops.push(crate::types::TransactionOp::Upgrade { 
                from: upgrade.from.clone(), 
                to: upgrade.to.clone(), 
                repo: upgrade.repo.clone() 
            });
        }
        
        let mut tx = crate::types::Transaction {
            id: uuid::Uuid::new_v4(),
            timestamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),
            operations: ops,
            status: crate::types::TransactionStatus::Pending,
            rollback_data: None,
        };
        
        self.tx_mgr.execute(tx).await?;
        Ok(())
    }
    
    /// Remove packages
    pub async fn remove(&mut self, packages: &[PackageId], cascade: bool) -> Result<()> {
        let resolver = DependencyResolver::new(self.db.clone())?;
        let plan = resolver.resolve_remove(packages, cascade)?;
        
        let ops: Vec<crate::types::TransactionOp> = plan.packages.iter()
            .map(|pkg| crate::types::TransactionOp::Remove { package: pkg.clone() })
            .collect();
        
        let mut tx = crate::types::Transaction {
            id: uuid::Uuid::new_v4(),
            timestamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),
            operations: ops,
            status: crate::types::TransactionStatus::Pending,
            rollback_data: None,
        };
        
        self.tx_mgr.execute(tx).await?;
        Ok(())
    }
    
    /// Upgrade system
    pub async fn upgrade(&mut self) -> Result<()> {
        let resolver = DependencyResolver::new(self.db.clone())?;
        let plan = resolver.resolve_upgrade()?;
        
        let mut ops = Vec::new();
        for pkg_id in &plan.upgrades {
            ops.push(crate::types::TransactionOp::Upgrade { 
                from: pkg_id.clone(), 
                to: pkg_id.clone(), // Would be resolved
                repo: "core".to_string() 
            });
        }
        for pkg_id in &plan.dependencies {
            ops.push(crate::types::TransactionOp::Install { 
                package: pkg_id.clone(), 
                repo: "core".to_string() 
            });
        }
        
        let mut tx = crate::types::Transaction {
            id: uuid::Uuid::new_v4(),
            timestamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),
            operations: ops,
            status: crate::types::TransactionStatus::Pending,
            rollback_data: None,
        };
        
        self.tx_mgr.execute(tx).await?;
        Ok(())
    }
    
    /// Sync repositories
    pub async fn sync(&self) -> Result<crate::repository::SyncResult> {
        self.repo_mgr.sync_all().await
    }
    
    /// Search packages
    pub fn search(&self, query: &str) -> Result<Vec<crate::types::SearchResult>> {
        let packages = self.db.search(query)?;
        Ok(packages.into_iter().map(|p| crate::types::SearchResult {
            package: p.id,
            description: p.description,
            repository: "local".to_string(),
            installed: self.db.is_installed(&p.id).unwrap_or(false),
            matched_terms: vec![query.to_string()],
        }).collect())
    }
    
    /// Build package from recipe
    pub async fn build(&mut self, recipe_path: &PathBuf) -> Result<crate::sandbox::BuildResult> {
        let mut sandbox = BuildSandbox::new(self.config.build.clone().into())?;
        let recipe = self.parse_recipe(recipe_path).await?;
        let package = sandbox.build(&recipe).await?;
        
        Ok(crate::sandbox::BuildResult {
            package,
            build_time: Duration::from_secs(0),
            output_path: PathBuf::new(),
            log: String::new(),
            success: true,
        })
    }
    
    async fn parse_recipe(&self, path: &PathBuf) -> Result<crate::types::BuildRecipe> {
        let content = tokio::fs::read_to_string(path).await?;
        // Parse TOML recipe
        Ok(toml::from_str(&content)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert!(!config.repositories.is_empty());
        assert_eq!(config.general.parallel_downloads, 8);
    }
    
    #[test]
    fn test_version_parsing() {
        let v = Version::parse("1.2.3").unwrap();
        assert_eq!(v.major, 1);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, 3);
    }
    
    #[test]
    fn test_version_comparison() {
        let v1 = Version::parse("1.2.3").unwrap();
        let v2 = Version::parse("1.2.4").unwrap();
        assert!(v1 < v2);
    }
    
    #[test]
    fn test_package_id() {
        let id = PackageId::new(
            "test".to_string(),
            Version::parse("1.0.0").unwrap(),
            Architecture::X86_64,
            1,
        );
        assert_eq!(id.name, "test");
        assert_eq!(id.build, 1);
    }
}