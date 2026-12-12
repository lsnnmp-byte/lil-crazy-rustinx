//! Package database using SQLite with Sled for file storage

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use sled::{Db, Tree};

use crate::types::{
    DatabaseStats, FileEntry, Package, PackageId, PackageScripts, Repository, Transaction,
    TransactionOp, TransactionStatus, Version,
};

/// Package database with SQLite index and Sled blob storage
pub struct PackageDatabase {
    db: Arc<Mutex<Connection>>,
    sled: Db,
    packages_tree: Tree,
    files_tree: Tree,
    repos_tree: Tree,
    transactions_tree: Tree,
    config_tree: Tree,
}

impl PackageDatabase {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        std::fs::create_dir_all(&path)?;
        
        let db_path = path.as_ref().join("packages.db");
        let conn = Connection::open(&db_path)?;
        
        let sled_path = path.as_ref().join("sled");
        let sled = sled::open(&sled_path)?;
        
        let packages_tree = sled.open_tree("packages")?;
        let files_tree = sled.open_tree("files")?;
        let repos_tree = sled.open_tree("repositories")?;
        let transactions_tree = sled.open_tree("transactions")?;
        let config_tree = sled.open_tree("config")?;
        
        let db = Self {
            db: Arc::new(Mutex::new(conn)),
            sled,
            packages_tree,
            files_tree,
            repos_tree,
            transactions_tree,
            config_tree,
        };
        
        db.init_schema()?;
        Ok(db)
    }
    
    fn init_schema(&self) -> Result<()> {
        let conn = self.db.lock().unwrap();
        
        conn.execute_batch(r#"
            CREATE TABLE IF NOT EXISTS packages (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                epoch INTEGER NOT NULL DEFAULT 0,
                architecture TEXT NOT NULL,
                build INTEGER NOT NULL,
                description TEXT,
                license TEXT,
                url TEXT,
                maintainer TEXT,
                install_size INTEGER NOT NULL,
                download_size INTEGER NOT NULL,
                sha256 TEXT NOT NULL,
                blake3 TEXT NOT NULL,
                signature TEXT,
                build_date INTEGER NOT NULL,
                packager TEXT NOT NULL,
                repository TEXT NOT NULL,
                installed INTEGER NOT NULL DEFAULT 0,
                install_date INTEGER,
                explicit INTEGER NOT NULL DEFAULT 1,
                UNIQUE(name, version, architecture, build)
            );
            
            CREATE INDEX IF NOT EXISTS idx_packages_name ON packages(name);
            CREATE INDEX IF NOT EXISTS idx_packages_installed ON packages(installed);
            CREATE INDEX IF NOT EXISTS idx_packages_repo ON packages(repository);
            
            CREATE TABLE IF NOT EXISTS dependencies (
                package_id TEXT NOT NULL,
                dep_name TEXT NOT NULL,
                dep_version_req TEXT NOT NULL,
                dep_architecture TEXT,
                dep_optional INTEGER NOT NULL DEFAULT 0,
                dep_repository TEXT,
                dep_type TEXT NOT NULL DEFAULT 'depends',
                PRIMARY KEY (package_id, dep_name, dep_type),
                FOREIGN KEY (package_id) REFERENCES packages(id) ON DELETE CASCADE
            );
            
            CREATE INDEX IF NOT EXISTS idx_deps_package ON dependencies(package_id);
            CREATE INDEX IF NOT EXISTS idx_deps_name ON dependencies(dep_name);
            
            CREATE TABLE IF NOT EXISTS package_files (
                package_id TEXT NOT NULL,
                path TEXT NOT NULL,
                size INTEGER NOT NULL,
                sha256 TEXT NOT NULL,
                mode INTEGER NOT NULL,
                owner TEXT NOT NULL,
                group TEXT NOT NULL,
                is_config INTEGER NOT NULL DEFAULT 0,
                is_symlink INTEGER NOT NULL DEFAULT 0,
                symlink_target TEXT,
                PRIMARY KEY (package_id, path),
                FOREIGN KEY (package_id) REFERENCES packages(id) ON DELETE CASCADE
            );
            
            CREATE INDEX IF NOT EXISTS idx_files_package ON package_files(package_id);
            CREATE INDEX IF NOT EXISTS idx_files_path ON package_files(path);
            
            CREATE TABLE IF NOT EXISTS provided_files (
                path TEXT PRIMARY KEY,
                package_id TEXT NOT NULL,
                FOREIGN KEY (package_id) REFERENCES packages(id) ON DELETE CASCADE
            );
            
            CREATE TABLE IF NOT EXISTS repositories (
                name TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                priority INTEGER NOT NULL DEFAULT 0,
                signature_key TEXT,
                architectures TEXT NOT NULL,
                last_sync INTEGER
            );
            
            CREATE TABLE IF NOT EXISTS transactions (
                id TEXT PRIMARY KEY,
                timestamp INTEGER NOT NULL,
                operations TEXT NOT NULL,
                status TEXT NOT NULL,
                rollback_data BLOB
            );
            
            CREATE INDEX IF NOT EXISTS idx_transactions_time ON transactions(timestamp);
            
            CREATE TABLE IF NOT EXISTS config (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
        "#)?;
        
        Ok(())
    }
    
    // Package operations
    pub fn add_package(&self, pkg: &Package, repo: &str) -> Result<()> {
        let conn = self.db.lock().unwrap();
        let tx = conn.transaction()?;
        
        let id = pkg.id.full_name();
        
        tx.execute(
            r#"
            INSERT OR REPLACE INTO packages (
                id, name, version, epoch, architecture, build,
                description, license, url, maintainer,
                install_size, download_size, sha256, blake3, signature,
                build_date, packager, repository, installed
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)
            "#,
            params![
                id,
                pkg.id.name,
                pkg.id.version.to_string(),
                pkg.id.version.epoch,
                pkg.id.architecture.to_string(),
                pkg.id.build,
                pkg.description,
                pkg.license,
                pkg.url,
                pkg.maintainer,
                pkg.install_size as i64,
                pkg.download_size as i64,
                pkg.sha256,
                pkg.blake3,
                pkg.signature,
                pkg.build_date as i64,
                pkg.packager,
                repo,
            ],
        )?;
        
        // Dependencies
        for dep in &pkg.dependencies {
            tx.execute(
                "INSERT OR REPLACE INTO dependencies (package_id, dep_name, dep_version_req, dep_architecture, dep_optional, dep_repository, dep_type) VALUES (?, ?, ?, ?, ?, ?, 'depends')",
                params![
                    id,
                    dep.name,
                    dep.version_req.to_string(),
                    dep.architecture.map(|a| a.to_string()),
                    dep.optional as i32,
                    dep.repository,
                ],
            )?;
        }
        
        // Provides
        for provide in &pkg.provides {
            tx.execute(
                "INSERT OR REPLACE INTO dependencies (package_id, dep_name, dep_version_req, dep_type) VALUES (?, ?, '', 'provides')",
                params![id, provide],
            )?;
        }
        
        // Conflicts
        for conflict in &pkg.conflicts {
            tx.execute(
                "INSERT OR REPLACE INTO dependencies (package_id, dep_name, dep_version_req, dep_type) VALUES (?, ?, '', 'conflicts')",
                params![id, conflict],
            )?;
        }
        
        // Replaces
        for replace in &pkg.replaces {
            tx.execute(
                "INSERT OR REPLACE INTO dependencies (package_id, dep_name, dep_version_req, dep_type) VALUES (?, ?, '', 'replaces')",
                params![id, replace],
            )?;
        }
        
        // Files (store in Sled for large data)
        let files_data = bincode::serialize(&pkg.files)?;
        self.files_tree.insert(&id, files_data)?;
        
        tx.commit()?;
        Ok(())
    }
    
    pub fn get_package(&self, id: &PackageId) -> Result<Option<Package>> {
        let conn = self.db.lock().unwrap();
        let id_str = id.full_name();
        
        let row = conn.query_row(
            "SELECT * FROM packages WHERE id = ?",
            params![id_str],
            |row| self.row_to_package(row),
        ).optional()?;
        
        if let Some(mut pkg) = row {
            // Load files from Sled
            if let Some(files_data) = self.files_tree.get(&id_str)? {
                pkg.files = bincode::deserialize(&files_data)?;
            }
            Ok(Some(pkg))
        } else {
            Ok(None)
        }
    }
    
    pub fn get_package_by_name(&self, name: &str) -> Result<Vec<Package>> {
        let conn = self.db.lock().unwrap();
        let mut stmt = conn.prepare("SELECT * FROM packages WHERE name = ? ORDER BY epoch DESC, major DESC, minor DESC, patch DESC")?;
        
        let packages = stmt.query_map(params![name], |row| self.row_to_package(row))?
            .collect::<Result<Vec<_>, _>>()?;
        
        Ok(packages)
    }
    
    pub fn is_installed(&self, id: &PackageId) -> Result<bool> {
        let conn = self.db.lock().unwrap();
        let id_str = id.full_name();
        let installed: i32 = conn.query_row(
            "SELECT installed FROM packages WHERE id = ?",
            params![id_str],
            |row| row.get(0),
        ).optional()?.unwrap_or(0);
        Ok(installed != 0)
    }
    
    pub fn mark_installed(&self, id: &PackageId, explicit: bool) -> Result<()> {
        let conn = self.db.lock().unwrap();
        let id_str = id.full_name();
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
        
        conn.execute(
            "UPDATE packages SET installed = 1, install_date = ?, explicit = ? WHERE id = ?",
            params![now, explicit as i32, id_str],
        )?;
        Ok(())
    }
    
    pub fn mark_removed(&self, id: &PackageId) -> Result<()> {
        let conn = self.db.lock().unwrap();
        let id_str = id.full_name();
        
        conn.execute(
            "UPDATE packages SET installed = 0, install_date = NULL WHERE id = ?",
            params![id_str],
        )?;
        Ok(())
    }
    
    pub fn list_installed(&self) -> Result<Vec<Package>> {
        let conn = self.db.lock().unwrap();
        let mut stmt = conn.prepare("SELECT * FROM packages WHERE installed = 1 ORDER BY name")?;
        
        let packages = stmt.query_map([], |row| self.row_to_package(row))?
            .collect::<Result<Vec<_>, _>>()?;
        
        Ok(packages)
    }
    
    pub fn list_all(&self) -> Result<Vec<Package>> {
        let conn = self.db.lock().unwrap();
        let mut stmt = conn.prepare("SELECT * FROM packages ORDER BY name, epoch DESC, major DESC, minor DESC, patch DESC")?;
        
        let packages = stmt.query_map([], |row| self.row_to_package(row))?
            .collect::<Result<Vec<_>, _>>()?;
        
        Ok(packages)
    }
    
    pub fn search(&self, query: &str) -> Result<Vec<Package>> {
        let conn = self.db.lock().unwrap();
        let like_query = format!("%{}%", query);
        
        let mut stmt = conn.prepare(
            "SELECT * FROM packages WHERE name LIKE ? OR description LIKE ? ORDER BY installed DESC, name"
        )?;
        
        let packages = stmt.query_map(params![like_query, like_query], |row| self.row_to_package(row))?
            .collect::<Result<Vec<_>, _>>()?;
        
        Ok(packages)
    }
    
    fn row_to_package(&self, row: &rusqlite::Row) -> rusqlite::Result<Package> {
        let id_str: String = row.get("id")?;
        let name: String = row.get("name")?;
        let version_str: String = row.get("version")?;
        let epoch: u32 = row.get("epoch")?;
        let arch_str: String = row.get("architecture")?;
        let build: u32 = row.get("build")?;
        
        let mut version = Version::parse(&version_str)?;
        version.epoch = epoch;
        
        let architecture = arch_str.parse().unwrap_or(crate::types::Architecture::Any);
        let id = PackageId::new(name.clone(), version, architecture, build);
        
        let files_data = self.files_tree.get(&id_str)?.unwrap_or_default();
        let files = if files_data.is_empty() {
            Vec::new()
        } else {
            bincode::deserialize(&files_data).unwrap_or_default()
        };
        
        Ok(Package {
            id,
            description: row.get("description")?,
            license: row.get("license")?,
            url: row.get("url")?,
            maintainer: row.get("maintainer")?,
            dependencies: Vec::new(), // Loaded separately if needed
            provides: Vec::new(),
            conflicts: Vec::new(),
            replaces: Vec::new(),
            recommends: Vec::new(),
            suggests: Vec::new(),
            install_size: row.get("install_size")? as u64,
            download_size: row.get("download_size")? as u64,
            sha256: row.get("sha256")?,
            blake3: row.get("blake3")?,
            signature: row.get("signature")?,
            build_date: row.get("build_date")? as u64,
            packager: row.get("packager")?,
            architecture,
            files,
            scripts: PackageScripts::default(),
            backup_files: Vec::new(),
            changelog: None,
        })
    }
    
    // Repository operations
    pub fn add_repository(&self, repo: &Repository) -> Result<()> {
        let conn = self.db.lock().unwrap();
        
        conn.execute(
            r#"
            INSERT OR REPLACE INTO repositories (name, url, enabled, priority, signature_key, architectures, last_sync)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                repo.name,
                repo.url,
                repo.enabled as i32,
                repo.priority,
                repo.signature_key,
                serde_json::to_string(&repo.architectures)?,
                repo.last_sync.map(|t| t as i64),
            ],
        )?;
        
        // Store full repo data in Sled
        let data = bincode::serialize(repo)?;
        self.repos_tree.insert(&repo.name, data)?;
        
        Ok(())
    }
    
    pub fn get_repository(&self, name: &str) -> Result<Option<Repository>> {
        if let Some(data) = self.repos_tree.get(name)? {
            Ok(Some(bincode::deserialize(&data)?))
        } else {
            Ok(None)
        }
    }
    
    pub fn list_repositories(&self) -> Result<Vec<Repository>> {
        let conn = self.db.lock().unwrap();
        let mut stmt = conn.prepare("SELECT name FROM repositories WHERE enabled = 1 ORDER BY priority DESC")?;
        
        let names: Vec<String> = stmt.query_map([], |row| row.get(0))?.collect::<Result<Vec<_>, _>>()?;
        
        let mut repos = Vec::new();
        for name in names {
            if let Some(repo) = self.get_repository(&name)? {
                repos.push(repo);
            }
        }
        
        Ok(repos)
    }
    
    // Transaction operations
    pub fn create_transaction(&self, ops: Vec<TransactionOp>) -> Result<Transaction> {
        let tx = Transaction {
            id: uuid::Uuid::new_v4(),
            timestamp: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            operations: ops,
            status: TransactionStatus::Pending,
            rollback_data: None,
        };
        
        let data = bincode::serialize(&tx)?;
        self.transactions_tree.insert(tx.id.to_string(), data)?;
        
        Ok(tx)
    }
    
    pub fn update_transaction_status(&self, id: uuid::Uuid, status: TransactionStatus, rollback: Option<RollbackData>) -> Result<()> {
        if let Some(data) = self.transactions_tree.get(id.to_string())? {
            let mut tx: Transaction = bincode::deserialize(&data)?;
            tx.status = status;
            tx.rollback_data = rollback;
            self.transactions_tree.insert(id.to_string(), bincode::serialize(&tx)?)?;
        }
        Ok(())
    }
    
    // Statistics
    pub fn stats(&self) -> Result<DatabaseStats> {
        let conn = self.db.lock().unwrap();
        
        let total_packages: i64 = conn.query_row("SELECT COUNT(*) FROM packages", [], |r| r.get(0))?;
        let installed_packages: i64 = conn.query_row("SELECT COUNT(*) FROM packages WHERE installed = 1", [], |r| r.get(0))?;
        let total_size: i64 = conn.query_row("SELECT SUM(install_size) FROM packages WHERE installed = 1", [], |r| r.get(0)).unwrap_or(0);
        let repos: i64 = conn.query_row("SELECT COUNT(*) FROM repositories WHERE enabled = 1", [], |r| r.get(0))?;
        
        // Find broken packages (missing dependencies)
        let broken = self.find_broken_packages()?;
        
        Ok(DatabaseStats {
            total_packages: total_packages as usize,
            installed_packages: installed_packages as usize,
            total_size: total_size as u64,
            repos: repos as usize,
            broken_packages: broken,
        })
    }
    
    fn find_broken_packages(&self) -> Result<Vec<PackageId>> {
        // Check if all dependencies of installed packages are satisfied
        let conn = self.db.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT p.id FROM packages p
             JOIN dependencies d ON p.id = d.package_id
             WHERE p.installed = 1 AND d.dep_type = 'depends' AND d.dep_optional = 0
             AND NOT EXISTS (
                 SELECT 1 FROM packages p2 WHERE p2.name = d.dep_name AND p2.installed = 1
             )"
        )?;
        
        let broken: Vec<String> = stmt.query_map([], |row| row.get(0))?.collect::<Result<Vec<_>, _>>()?;
        
        Ok(broken.into_iter().filter_map(|s| s.parse().ok()).collect())
    }
    
    // Config
    pub fn set_config(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.db.lock().unwrap();
        conn.execute("INSERT OR REPLACE INTO config (key, value) VALUES (?, ?)", params![key, value])?;
        self.config_tree.insert(key, value.as_bytes())?;
        Ok(())
    }
    
    pub fn get_config(&self, key: &str) -> Result<Option<String>> {
        if let Some(data) = self.config_tree.get(key)? {
            Ok(Some(String::from_utf8(data.to_vec())?))
        } else {
            Ok(None)
        }
    }
}

// Rollback data structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackData {
    pub installed_files: HashMap<PathBuf, Vec<u8>>,
    pub removed_files: Vec<PathBuf>,
    pub modified_configs: HashMap<PathBuf, Vec<u8>>,
    pub database_snapshot: Vec<u8>,
}