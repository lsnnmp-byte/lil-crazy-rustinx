//! Transaction manager for atomic package operations

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, Result};
use capsule::{Capsule, CapsuleBuilder};
use nix::mount::{mount, MsFlags, MntFlags};
use rustix::fs::{openat, Mode, OFlags};
use tokio::fs;
use tokio::process::Command;

use crate::types::{
    FileEntry, Package, PackageId, PackageScripts, RollbackData, Transaction, TransactionOp,
    TransactionStatus,
};
use crate::database::PackageDatabase;
use crate::repository::RepositoryManager;

/// Transaction manager for atomic install/remove/upgrade
pub struct TransactionManager {
    db: Arc<PackageDatabase>,
    repo_mgr: Arc<RepositoryManager>,
    root_dir: PathBuf,
    hooks_dir: PathBuf,
    capsule: Capsule,
}

impl TransactionManager {
    pub fn new(
        db: Arc<PackageDatabase>,
        repo_mgr: Arc<RepositoryManager>,
        root_dir: PathBuf,
    ) -> Result<Self> {
        let hooks_dir = root_dir.join("etc/retro-pkg/hooks");
        std::fs::create_dir_all(&hooks_dir)?;
        
        // Create sandbox capsule
        let capsule = CapsuleBuilder::new()
            .with_rootfs(root_dir.clone())
            .with_network(false)
            .with_dev(true)
            .with_proc(true)
            .with_sys(true)
            .with_tmp(true)
            .build()?;
        
        Ok(Self {
            db,
            repo_mgr,
            root_dir,
            hooks_dir,
            capsule,
        })
    }
    
    /// Execute a transaction atomically
    pub async fn execute(&mut self, mut tx: Transaction) -> Result<Transaction> {
        tx.status = TransactionStatus::InProgress;
        self.db.update_transaction_status(tx.id, tx.status.clone(), None)?;
        
        let mut rollback = RollbackData {
            installed_files: HashMap::new(),
            removed_files: Vec::new(),
            modified_configs: HashMap::new(),
            database_snapshot: self.snapshot_database()?,
        };
        
        let result = async {
            for op in &tx.operations {
                match op {
                    TransactionOp::Install { package, repo } => {
                        self.install_package(package, repo, &mut rollback).await?;
                    }
                    TransactionOp::Remove { package } => {
                        self.remove_package(package, &mut rollback).await?;
                    }
                    TransactionOp::Upgrade { from, to, repo } => {
                        self.remove_package(from, &mut rollback).await?;
                        self.install_package(to, repo, &mut rollback).await?;
                    }
                    TransactionOp::Downgrade { from, to, repo } => {
                        self.remove_package(from, &mut rollback).await?;
                        self.install_package(to, repo, &mut rollback).await?;
                    }
                    TransactionOp::Reinstall { package, repo } => {
                        self.remove_package(package, &mut rollback).await?;
                        self.install_package(package, repo, &mut rollback).await?;
                    }
                }
            }
            Ok::<_, anyhow::Error>(())
        }.await;
        
        match result {
            Ok(_) => {
                tx.status = TransactionStatus::Completed;
                self.db.update_transaction_status(tx.id, tx.status.clone(), None)?;
                // Run post-transaction hooks
                self.run_hooks("post-transaction").await?;
            }
            Err(e) => {
                tx.status = TransactionStatus::Failed;
                self.rollback(&rollback).await?;
                tx.status = TransactionStatus::RolledBack;
                self.db.update_transaction_status(tx.id, tx.status.clone(), Some(rollback))?;
                return Err(e);
            }
        }
        
        Ok(tx)
    }
    
    async fn install_package(
        &mut self,
        pkg_id: &PackageId,
        repo_name: &str,
        rollback: &mut RollbackData,
    ) -> Result<()> {
        tracing::info!("Installing package: {}", pkg_id);
        
        // Get package info
        let pkg = self.db.get_package(pkg_id)?
            .ok_or_else(|| anyhow!("Package not found: {}", pkg_id))?;
        
        // Run pre-install script
        self.run_script(&pkg.scripts.pre_install, &pkg).await?;
        
        // Download package
        let repo = self.db.get_repository(repo_name)?
            .ok_or_else(|| anyhow!("Repository not found: {}", repo_name))?;
        
        let pkg_file = self.repo_mgr.download_package(&pkg, &repo).await?;
        
        // Extract package
        self.extract_package(&pkg_file, &pkg, rollback).await?;
        
        // Run post-install script
        self.run_script(&pkg.scripts.post_install, &pkg).await?;
        
        // Update database
        self.db.mark_installed(pkg_id, true)?;
        
        // Update file database
        self.register_files(pkg_id, &pkg.files)?;
        
        Ok(())
    }
    
    async fn remove_package(
        &mut self,
        pkg_id: &PackageId,
        rollback: &mut RollbackData,
    ) -> Result<()> {
        tracing::info!("Removing package: {}", pkg_id);
        
        let pkg = self.db.get_package(pkg_id)?
            .ok_or_else(|| anyhow!("Package not found: {}", pkg_id))?;
        
        // Run pre-remove script
        self.run_script(&pkg.scripts.pre_remove, &pkg).await?;
        
        // Remove files
        for file in &pkg.files {
            let path = self.root_dir.join(file.path.strip_prefix("/").unwrap_or(&file.path));
            
            if path.exists() {
                // Backup config files
                if file.is_config {
                    let content = fs::read(&path).await?;
                    rollback.modified_configs.insert(file.path.clone(), content);
                }
                
                // Backup file for rollback
                let content = fs::read(&path).await?;
                rollback.installed_files.insert(file.path.clone(), content);
                rollback.removed_files.push(file.path.clone());
                
                fs::remove_file(&path).await?;
            }
        }
        
        // Run post-remove script
        self.run_script(&pkg.scripts.post_remove, &pkg).await?;
        
        // Update database
        self.db.mark_removed(pkg_id)?;
        self.unregister_files(pkg_id)?;
        
        Ok(())
    }
    
    async fn extract_package(
        &mut self,
        pkg_file: &Path,
        pkg: &Package,
        rollback: &mut RollbackData,
    ) -> Result<()> {
        use tar::Archive;
        use zstd::stream::read::Decoder;
        
        let file = fs::File::open(pkg_file).await?;
        let decoder = Decoder::new(file)?;
        let mut archive = Archive::new(decoder);
        
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry.path()?;
            
            let dest = self.root_dir.join(path.strip_prefix("/").unwrap_or(&path));
            
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).await?;
            }
            
            // Backup existing file for rollback
            if dest.exists() {
                let content = fs::read(&dest).await?;
                rollback.installed_files.insert(path.to_path_buf(), content);
            } else {
                rollback.removed_files.push(path.to_path_buf());
            }
            
            entry.unpack(&dest)?;
            
            // Set permissions
            let metadata = entry.header().metadata()?;
            let mut perms = fs::metadata(&dest).await?.permissions();
            perms.set_mode(metadata.mode());
            fs::set_permissions(&dest, perms).await?;
        }
        
        Ok(())
    }
    
    async fn run_script(&self, script: &Option<String>, pkg: &Package) -> Result<()> {
        if let Some(script) = script {
            tracing::debug!("Running script for {}: {}", pkg.id, script);
            
            // Run in sandbox
            let mut child = self.capsule.command("sh")
                .arg("-c")
                .arg(script)
                .env("PKG_NAME", &pkg.id.name)
                .env("PKG_VERSION", pkg.id.version.to_string())
                .env("PKG_PREFIX", self.root_dir.to_string_lossy().to_string())
                .spawn()?;
            
            let status = child.wait().await?;
            if !status.success() {
                return Err(anyhow!("Script failed with exit code: {}", status.code().unwrap_or(-1)));
            }
        }
        Ok(())
    }
    
    async fn run_hooks(&self, hook_name: &str) -> Result<()> {
        let hooks_dir = self.hooks_dir.join(hook_name + ".d");
        if !hooks_dir.exists() {
            return Ok(());
        }
        
        let mut entries = fs::read_dir(&hooks_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().map_or(false, |e| e == "sh" || e == "hook") {
                let mut child = Command::new(&path).spawn()?;
                child.wait().await?;
            }
        }
        Ok(())
    }
    
    fn register_files(&self, pkg_id: &PackageId, files: &[FileEntry]) -> Result<()> {
        let conn = self.db.db.lock().unwrap();
        let id_str = pkg_id.full_name();
        
        for file in files {
            conn.execute(
                r#"
                INSERT OR REPLACE INTO package_files 
                (package_id, path, size, sha256, mode, owner, group, is_config, is_symlink, symlink_target)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    id_str,
                    file.path.to_string_lossy().to_string(),
                    file.size as i64,
                    file.sha256,
                    file.mode as i32,
                    file.owner,
                    file.group,
                    file.is_config as i32,
                    file.is_symlink as i32,
                    file.symlink_target.as_ref().map(|p| p.to_string_lossy().to_string()),
                ],
            )?;
            
            // Track file ownership for conflict detection
            conn.execute(
                "INSERT OR REPLACE INTO provided_files (path, package_id) VALUES (?, ?)",
                params![file.path.to_string_lossy().to_string(), id_str],
            )?;
        }
        
        Ok(())
    }
    
    fn unregister_files(&self, pkg_id: &PackageId) -> Result<()> {
        let conn = self.db.db.lock().unwrap();
        let id_str = pkg_id.full_name();
        
        conn.execute("DELETE FROM package_files WHERE package_id = ?", params![id_str])?;
        conn.execute("DELETE FROM provided_files WHERE package_id = ?", params![id_str])?;
        
        Ok(())
    }
    
    fn snapshot_database(&self) -> Result<Vec<u8>> {
        // In a real implementation, this would use SQLite's backup API
        // For now, return empty
        Ok(Vec::new())
    }
    
    async fn rollback(&self, rollback: &RollbackData) -> Result<()> {
        tracing::warn!("Rolling back transaction");
        
        // Restore removed files
        for path in &rollback.removed_files {
            let full_path = self.root_dir.join(path.strip_prefix("/").unwrap_or(path));
            if full_path.exists() {
                fs::remove_file(&full_path).await?;
            }
        }
        
        // Restore modified files
        for (path, content) in &rollback.installed_files {
            let full_path = self.root_dir.join(path.strip_prefix("/").unwrap_or(path));
            if let Some(parent) = full_path.parent() {
                fs::create_dir_all(parent).await?;
            }
            fs::write(&full_path, content).await?;
        }
        
        // Restore config files
        for (path, content) in &rollback.modified_configs {
            let full_path = self.root_dir.join(path.strip_prefix("/").unwrap_or(path));
            fs::write(&full_path, content).await?;
        }
        
        // Restore database snapshot
        // (Would use SQLite backup API)
        
        Ok(())
    }
    
    /// Verify package integrity
    pub async fn verify_package(&self, pkg_id: &PackageId) -> Result<VerificationResult> {
        let pkg = self.db.get_package(pkg_id)?
            .ok_or_else(|| anyhow!("Package not found: {}", pkg_id))?;
        
        let mut missing = Vec::new();
        let mut modified = Vec::new();
        let mut mismatched = Vec::new();
        
        for file in &pkg.files {
            let path = self.root_dir.join(file.path.strip_prefix("/").unwrap_or(&file.path));
            
            if !path.exists() {
                missing.push(file.path.clone());
                continue;
            }
            
            // Check hash
            let content = fs::read(&path).await?;
            let hash = format!("{:x}", sha2::Sha256::digest(&content));
            
            if hash != file.sha256 {
                mismatched.push(file.path.clone());
            }
            
            // Check permissions
            let meta = fs::metadata(&path).await?;
            let mode = meta.permissions().mode() & 0o777;
            if mode != file.mode {
                modified.push(file.path.clone());
            }
        }
        
        Ok(VerificationResult {
            package: pkg_id.clone(),
            missing_files: missing,
            modified_files: modified,
            mismatched_files: mismatched,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub package: PackageId,
    pub missing_files: Vec<PathBuf>,
    pub modified_files: Vec<PathBuf>,
    pub mismatched_files: Vec<PathBuf>,
}

impl VerificationResult {
    pub fn is_ok(&self) -> bool {
        self.missing_files.is_empty() && self.modified_files.is_empty() && self.mismatched_files.is_empty()
    }
}