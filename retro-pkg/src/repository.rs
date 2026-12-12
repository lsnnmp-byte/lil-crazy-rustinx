//! Repository management for RetroOS Package Manager

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, Result};
use reqwest::{Client, header};
use serde::{Deserialize, Serialize};
use tokio::fs;
use tokio::io::AsyncWriteExt;

use crate::types::{Architecture, Package, PackageId, Repository, Version};
use crate::database::PackageDatabase;

/// Repository manager for syncing and downloading packages
pub struct RepositoryManager {
    client: Client,
    db: Arc<PackageDatabase>,
    cache_dir: PathBuf,
    download_dir: PathBuf,
    config: RepositoryConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub max_parallel_downloads: usize,
    pub download_timeout: Duration,
    pub verify_signatures: bool,
    pub allow_insecure: bool,
    pub compression: CompressionType,
    pub mirror_sort: MirrorSortMethod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionType {
    Zstd,
    Gzip,
    Xz,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MirrorSortMethod {
    Rate,
    Latency,
    Random,
    Geographic,
}

impl Default for RepositoryConfig {
    fn default() -> Self {
        Self {
            max_parallel_downloads: 8,
            download_timeout: Duration::from_secs(300),
            verify_signatures: true,
            allow_insecure: false,
            compression: CompressionType::Zstd,
            mirror_sort: MirrorSortMethod::Rate,
        }
    }
}

impl RepositoryManager {
    pub fn new(db: Arc<PackageDatabase>, cache_dir: PathBuf) -> Result<Self> {
        let download_dir = cache_dir.join("downloads");
        let repo_dir = cache_dir.join("repos");
        
        std::fs::create_dir_all(&download_dir)?;
        std::fs::create_dir_all(&repo_dir)?;
        
        let client = Client::builder()
            .timeout(Duration::from_secs(300))
            .user_agent("retro-pkg/0.1")
            .build()?;
        
        Ok(Self {
            client,
            db,
            cache_dir,
            download_dir,
            config: RepositoryConfig::default(),
        })
    }
    
    /// Sync all enabled repositories
    pub async fn sync_all(&self) -> Result<SyncResult> {
        let repos = self.db.list_repositories()?;
        let mut results = Vec::new();
        
        for repo in repos {
            if repo.enabled {
                match self.sync_repository(&repo).await {
                    Ok(result) => results.push(result),
                    Err(e) => {
                        tracing::error!("Failed to sync {}: {}", repo.name, e);
                        results.push(SyncResult {
                            repo: repo.name,
                            success: false,
                            packages_added: 0,
                            packages_updated: 0,
                            packages_removed: 0,
                            error: Some(e.to_string()),
                        });
                    }
                }
            }
        }
        
        Ok(SyncResult {
            repo: "all".to_string(),
            success: results.iter().all(|r| r.success),
            packages_added: results.iter().map(|r| r.packages_added).sum(),
            packages_updated: results.iter().map(|r| r.packages_updated).sum(),
            packages_removed: results.iter().map(|r| r.packages_removed).sum(),
            error: None,
        })
    }
    
    /// Sync a single repository
    pub async fn sync_repository(&self, repo: &Repository) -> Result<SyncResult> {
        tracing::info!("Syncing repository: {}", repo.name);
        
        // Download repository database
        let db_url = format!("{}/{}", repo.url.trim_end_matches('/'), "retro.db.tar.zst");
        let db_path = self.cache_dir.join("repos").join(format!("{}.db.tar.zst", repo.name));
        
        self.download_file(&db_url, &db_path).await?;
        
        // Verify signature if present
        if self.config.verify_signatures {
            if let Some(sig_key) = &repo.signature_key {
                self.verify_signature(&db_path, sig_key).await?;
            }
        }
        
        // Extract and parse database
        let packages = self.parse_repo_db(&db_path, &repo.name).await?;
        
        let mut added = 0;
        let mut updated = 0;
        
        for pkg in packages {
            if let Some(existing) = self.db.get_package(&pkg.id)? {
                if existing.id.version < pkg.id.version {
                    self.db.add_package(&pkg, &repo.name)?;
                    updated += 1;
                }
            } else {
                self.db.add_package(&pkg, &repo.name)?;
                added += 1;
            }
        }
        
        // Update last sync time
        let mut repo = repo.clone();
        repo.last_sync = Some(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs());
        self.db.add_repository(&repo)?;
        
        Ok(SyncResult {
            repo: repo.name,
            success: true,
            packages_added: added,
            packages_updated: updated,
            packages_removed: 0,
            error: None,
        })
    }
    
    /// Parse repository database (tar.zst format)
    async fn parse_repo_db(&self, path: &Path, repo_name: &str) -> Result<Vec<Package>> {
        use tar::Archive;
        use zstd::stream::read::Decoder;
        
        let file = fs::File::open(path).await?;
        let decoder = Decoder::new(file)?;
        let mut archive = Archive::new(decoder);
        
        let mut packages = Vec::new();
        
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry.path()?.to_string_lossy().to_string();
            
            if path.ends_with("/desc") {
                let mut content = Vec::new();
                entry.read_to_end(&mut content)?;
                
                if let Some(pkg) = Self::parse_desc(&content, repo_name)? {
                    packages.push(pkg);
                }
            }
        }
        
        Ok(packages)
    }
    
    fn parse_desc(content: &[u8], repo: &str) -> Result<Option<Package>> {
        let text = String::from_utf8_lossy(content);
        let mut fields = HashMap::new();
        let mut current_key = String::new();
        let mut current_value = String::new();
        
        for line in text.lines() {
            if line.starts_with('%') && line.ends_with('%') {
                if !current_key.is_empty() {
                    fields.insert(current_key.clone(), current_value.trim().to_string());
                }
                current_key = line[1..line.len()-1].to_string();
                current_value.clear();
            } else {
                current_value.push_str(line);
                current_value.push('\n');
            }
        }
        if !current_key.is_empty() {
            fields.insert(current_key, current_value.trim().to_string());
        }
        
        // Required fields
        let name = fields.get("NAME").ok_or_else(|| anyhow!("Missing NAME"))?;
        let version_str = fields.get("VERSION").ok_or_else(|| anyhow!("Missing VERSION"))?;
        let arch_str = fields.get("ARCH").unwrap_or(&"any".to_string());
        let build_str = fields.get("BUILD").unwrap_or(&"1".to_string());
        
        let version = Version::parse(version_str)?;
        let architecture = arch_str.parse()?;
        let build = build_str.parse()?;
        
        let id = PackageId::new(name.clone(), version, architecture, build);
        
        // Check if already exists in DB
        // (We'll check in the caller)
        
        Ok(Some(Package {
            id,
            description: fields.get("DESC").cloned().unwrap_or_default(),
            license: fields.get("LICENSE").cloned().unwrap_or_default(),
            url: fields.get("URL").cloned().unwrap_or_default(),
            maintainer: fields.get("PACKAGER").cloned().unwrap_or_default(),
            dependencies: Self::parse_deps(&fields, "DEPENDS")?,
            provides: Self::parse_list(&fields, "PROVIDES"),
            conflicts: Self::parse_list(&fields, "CONFLICTS"),
            replaces: Self::parse_list(&fields, "REPLACES"),
            recommends: Vec::new(),
            suggests: Vec::new(),
            install_size: fields.get("SIZE").and_then(|s| s.parse().ok()).unwrap_or(0),
            download_size: 0,
            sha256: fields.get("SHA256SUM").cloned().unwrap_or_default(),
            blake3: fields.get("BLAKE3SUM").cloned().unwrap_or_default(),
            signature: fields.get("SIGNATURE").cloned(),
            build_date: fields.get("BUILDDATE").and_then(|s| s.parse().ok()).unwrap_or(0),
            packager: fields.get("PACKAGER").cloned().unwrap_or_default(),
            architecture,
            files: Vec::new(), // Parsed from files entry
            scripts: Default::default(),
            backup_files: Self::parse_list(&fields, "BACKUP").into_iter().map(PathBuf::from).collect(),
            changelog: fields.get("CHANGELOG").cloned(),
        }))
    }
    
    fn parse_deps(fields: &HashMap<String, String>, key: &str) -> Result<Vec<crate::types::Dependency>> {
        let mut deps = Vec::new();
        
        if let Some(deps_str) = fields.get(key) {
            for dep in deps_str.split_whitespace() {
                // Parse: name>=version, name<=version, name=version, name
                let dep = if let Some(idx) = dep.find(|c: char| !c.is_alphanumeric() && c != '-' && c != '_') {
                    let name = &dep[..idx];
                    let version_req = &dep[idx..];
                    crate::types::Dependency::new(name.to_string(), crate::types::VersionReq::parse(version_req)?)
                } else {
                    crate::types::Dependency::new(dep.to_string(), crate::types::VersionReq::Any)
                };
                deps.push(dep);
            }
        }
        
        Ok(deps)
    }
    
    fn parse_list(fields: &HashMap<String, String>, key: &str) -> Vec<String> {
        fields.get(key)
            .map(|s| s.split_whitespace().map(|s| s.to_string()).collect())
            .unwrap_or_default()
    }
    
    /// Download a package file
    pub async fn download_package(&self, pkg: &Package, repo: &Repository) -> Result<PathBuf> {
        let filename = format!("{}.pkg.tar.zst", pkg.id.full_name());
        let url = format!("{}/{}", repo.url.trim_end_matches('/'), filename);
        let dest = self.download_dir.join(&filename);
        
        if dest.exists() {
            // Verify checksum
            if self.verify_checksum(&dest, &pkg.sha256).await? {
                return Ok(dest);
            }
        }
        
        self.download_file(&url, &dest).await?;
        
        if !self.verify_checksum(&dest, &pkg.sha256).await? {
            fs::remove_file(&dest).await?;
            return Err(anyhow!("Checksum verification failed for {}", filename));
        }
        
        Ok(dest)
    }
    
    async fn download_file(&self, url: &str, dest: &Path) -> Result<()> {
        let mut response = self.client.get(url).send().await?;
        
        if !response.status().is_success() {
            return Err(anyhow!("Download failed: {}", response.status()));
        }
        
        let mut file = fs::File::create(dest).await?;
        let mut stream = response.bytes_stream();
        
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            file.write_all(&chunk).await?;
        }
        
        file.flush().await?;
        Ok(())
    }
    
    async fn verify_checksum(&self, path: &Path, expected_sha256: &str) -> Result<bool> {
        use sha2::{Sha256, Digest};
        
        let mut file = fs::File::open(path).await?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 8192];
        
        loop {
            let n = tokio::io::AsyncReadExt::read(&mut file, &mut buffer).await?;
            if n == 0 { break; }
            hasher.update(&buffer[..n]);
        }
        
        let hash = format!("{:x}", hasher.finalize());
        Ok(hash == expected_sha256)
    }
    
    async fn verify_signature(&self, path: &Path, key_id: &str) -> Result<()> {
        // Verify PGP signature using sequoia-openpgp
        // Simplified implementation
        let sig_path = path.with_extension("sig");
        if !sig_path.exists() {
            return Err(anyhow!("Signature file not found"));
        }
        
        // In real implementation, use sequoia-openpgp to verify
        tracing::debug!("Verifying signature for {} with key {}", path.display(), key_id);
        Ok(())
    }
    
    /// Add a new repository
    pub async fn add_repository(&self, name: &str, url: &str, signature_key: Option<String>) -> Result<()> {
        // Try to sync to validate
        let repo = Repository {
            name: name.to_string(),
            url: url.to_string(),
            enabled: true,
            priority: 0,
            signature_key,
            architectures: vec![Architecture::current(), Architecture::Any],
            last_sync: None,
            packages: HashMap::new(),
        };
        
        self.sync_repository(&repo).await?;
        self.db.add_repository(&repo)?;
        
        Ok(())
    }
    
    /// Remove a repository
    pub fn remove_repository(&self, name: &str) -> Result<()> {
        // Mark as disabled in DB
        let mut repo = self.db.get_repository(name)?.ok_or_else(|| anyhow!("Repository not found"))?;
        repo.enabled = false;
        self.db.add_repository(&repo)?;
        Ok(())
    }
    
    /// Get repository status
    pub fn get_repo_status(&self, name: &str) -> Result<RepoStatus> {
        let repo = self.db.get_repository(name)?.ok_or_else(|| anyhow!("Repository not found"))?;
        
        let conn = self.db.db.lock().unwrap();
        let pkg_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM packages WHERE repository = ?",
            params![name],
            |r| r.get(0),
        )?;
        
        Ok(RepoStatus {
            name: repo.name,
            url: repo.url,
            enabled: repo.enabled,
            priority: repo.priority,
            package_count: pkg_count as usize,
            last_sync: repo.last_sync,
        })
    }
    
    /// Clean download cache
    pub async fn clean_cache(&self, max_age: Duration) -> Result<usize> {
        let mut removed = 0;
        let cutoff = SystemTime::now() - max_age;
        
        let mut entries = fs::read_dir(&self.download_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let meta = entry.metadata().await?;
            if let Ok(modified) = meta.modified() {
                if modified < cutoff {
                    fs::remove_file(entry.path()).await?;
                    removed += 1;
                }
            }
        }
        
        Ok(removed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResult {
    pub repo: String,
    pub success: bool,
    pub packages_added: usize,
    pub packages_updated: usize,
    pub packages_removed: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoStatus {
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub priority: i32,
    pub package_count: usize,
    pub last_sync: Option<u64>,
}