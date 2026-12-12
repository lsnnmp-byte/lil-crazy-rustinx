//! Secure build sandbox using capsule

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};

use anyhow::{anyhow, Result};
use capsule::{Capsule, CapsuleBuilder, Mount, MountFlags};
use nix::sched::{CloneFlags, unshare};
use nix::unistd::{Gid, Uid, chroot, pivot_root};
use tokio::fs;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::time::timeout;

use crate::types::{Architecture, BuildRecipe, Dependency, Package, PackageId, Version};

/// Build sandbox for secure package compilation
pub struct BuildSandbox {
    capsule: Capsule,
    work_dir: PathBuf,
    src_dir: PathBuf,
    pkg_dir: PathBuf,
    output_dir: PathBuf,
    config: SandboxConfig,
}

#[derive(Debug, Clone)]
pub struct SandboxConfig {
    pub max_build_time: Duration,
    pub max_memory: Option<u64>, // bytes
    pub max_cpu_cores: Option<usize>,
    pub network_access: bool,
    pub use_ccache: bool,
    pub ccache_dir: Option<PathBuf>,
    pub make_jobs: usize,
    pub env_vars: HashMap<String, String>,
    pub bind_mounts: Vec<(PathBuf, PathBuf)>, // (host, guest)
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            max_build_time: Duration::from_secs(3600), // 1 hour
            max_memory: Some(8 * 1024 * 1024 * 1024), // 8GB
            max_cpu_cores: None,
            network_access: false,
            use_ccache: true,
            ccache_dir: Some(PathBuf::from("/var/cache/ccache")),
            make_jobs: num_cpus::get(),
            env_vars: HashMap::new(),
            bind_mounts: Vec::new(),
        }
    }
}

impl BuildSandbox {
    pub fn new(config: SandboxConfig) -> Result<Self> {
        let work_dir = std::env::temp_dir().join("retro-pkg-build");
        let src_dir = work_dir.join("src");
        let pkg_dir = work_dir.join("pkg");
        let output_dir = work_dir.join("output");
        
        std::fs::create_dir_all(&src_dir)?;
        std::fs::create_dir_all(&pkg_dir)?;
        std::fs::create_dir_all(&output_dir)?;
        
        let mut builder = CapsuleBuilder::new()
            .with_rootfs("/")
            .with_network(config.network_access)
            .with_dev(true)
            .with_proc(true)
            .with_sys(true)
            .with_tmp(true)
            .with_hostname("retro-pkg-build")
            .with_user_namespace(true)
            .with_uid_map(vec![(1000, 0, 1)]) // builder user
            .with_gid_map(vec![(1000, 0, 1)]);
        
        // Add bind mounts
        for (host, guest) in &config.bind_mounts {
            builder = builder.with_mount(Mount::bind(host, guest).readonly(false));
        }
        
        // Add ccache mount
        if config.use_ccache {
            if let Some(ccache_dir) = &config.ccache_dir {
                builder = builder.with_mount(Mount::bind(ccache_dir, "/var/cache/ccache").readonly(false));
            }
        }
        
        // Bind source and output directories
        builder = builder
            .with_mount(Mount::bind(&src_dir, "/build/src").readonly(false))
            .with_mount(Mount::bind(&pkg_dir, "/build/pkg").readonly(false))
            .with_mount(Mount::bind(&output_dir, "/build/output").readonly(false));
        
        let capsule = builder.build()?;
        
        Ok(Self {
            capsule,
            work_dir,
            src_dir,
            pkg_dir,
            output_dir,
            config,
        })
    }
    
    /// Build a package from a recipe
    pub async fn build(&mut self, recipe: &BuildRecipe) -> Result<Package> {
        tracing::info!("Building package: {} {}", recipe.pkgname, recipe.pkgver);
        
        // Prepare source
        self.prepare_sources(recipe).await?;
        
        // Install build dependencies
        self.install_build_deps(recipe).await?;
        
        // Run prepare()
        if let Some(prepare) = &recipe.prepare {
            self.run_build_step("prepare", prepare).await?;
        }
        
        // Run build()
        self.run_build_step("build", &recipe.build).await?;
        
        // Run check()
        if let Some(check) = &recipe.check {
            self.run_build_step("check", check).await?;
        }
        
        // Run package()
        self.run_build_step("package", &recipe.package).await?;
        
        // Collect built package
        let pkg = self.collect_package(recipe).await?;
        
        Ok(pkg)
    }
    
    async fn prepare_sources(&self, recipe: &BuildRecipe) -> Result<()> {
        for source in &recipe.source {
            let dest = if let Some(dest) = &source.dest {
                self.src_dir.join(dest)
            } else {
                // Extract filename from URL
                let filename = source.url.split('/').last().unwrap_or("source");
                self.src_dir.join(filename)
            };
            
            // Download source
            self.download_source(&source.url, &dest).await?;
            
            // Verify checksum
            // (Would verify against recipe.sha256sums/blake3sums)
            
            // Extract if needed
            if source.extract {
                self.extract_source(&dest).await?;
            }
        }
        
        Ok(())
    }
    
    async fn download_source(&self, url: &str, dest: &Path) -> Result<()> {
        let client = reqwest::Client::new();
        let mut response = client.get(url).send().await?;
        
        if !response.status().is_success() {
            return Err(anyhow!("Failed to download {}: {}", url, response.status()));
        }
        
        let mut file = fs::File::create(dest).await?;
        let mut stream = response.bytes_stream();
        
        while let Some(chunk) = stream.next().await {
            file.write_all(&chunk?).await?;
        }
        
        Ok(())
    }
    
    async fn extract_source(&self, path: &Path) -> Result<()> {
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        
        let mut cmd = match ext {
            "gz" | "tgz" | "tar.gz" => Command::new("tar").args(["-xzf", &path.to_string_lossy()]),
            "bz2" | "tbz2" | "tar.bz2" => Command::new("tar").args(["-xjf", &path.to_string_lossy()]),
            "xz" | "txz" | "tar.xz" => Command::new("tar").args(["-xJf", &path.to_string_lossy()]),
            "zst" | "tzst" | "tar.zst" => Command::new("tar").args(["--zstd", "-xf", &path.to_string_lossy()]),
            "zip" => Command::new("unzip").args([&path.to_string_lossy()]),
            _ => return Ok(()), // Not an archive
        };
        
        cmd.current_dir(&self.src_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(anyhow!("Failed to extract {}: {}", path.display(), String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    async fn install_build_deps(&self, recipe: &BuildRecipe) -> Result<()> {
        let mut deps = Vec::new();
        deps.extend(recipe.makedepends.iter().map(|d| d.name.clone()));
        deps.extend(recipe.checkdepends.iter().map(|d| d.name.clone()));
        
        if !deps.is_empty() {
            // In a real implementation, this would use retro-pkg to install deps
            tracing::info!("Would install build dependencies: {:?}", deps);
        }
        
        Ok(())
    }
    
    async fn run_build_step(&mut self, name: &str, script: &str) -> Result<()> {
        tracing::info!("Running {} step", name);
        
        // Set up environment
        let mut env = HashMap::new();
        env.insert("srcdir".to_string(), "/build/src".to_string());
        env.insert("pkgdir".to_string(), "/build/pkg".to_string());
        env.insert("startdir".to_string(), "/build".to_string());
        env.extend(self.config.env_vars.clone());
        
        // Add ccache
        if self.config.use_ccache {
            env.insert("CCACHE_DIR".to_string(), "/var/cache/ccache".to_string());
            env.insert("PATH".to_string(), "/usr/lib/ccache:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string());
        }
        
        // Set make jobs
        env.insert("MAKEFLAGS".to_string(), format!("-j{}", self.config.make_jobs));
        
        // Run in capsule
        let mut child = self.capsule.command("sh")
            .arg("-c")
            .arg(script)
            .current_dir("/build/src")
            .envs(&env)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        
        // Stream output with timeout
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        
        let read_stdout = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Some(line) = reader.next_line().await.unwrap_or(None) {
                tracing::debug!("[{}] {}", name, line);
            }
        });
        
        let read_stderr = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            while let Some(line) = reader.next_line().await.unwrap_or(None) {
                tracing::warn!("[{} stderr] {}", name, line);
            }
        });
        
        let result = timeout(self.config.max_build_time, child.wait()).await;
        
        read_stdout.await.ok();
        read_stderr.await.ok();
        
        match result {
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(anyhow!("{} step failed with exit code {}", name, status.code().unwrap_or(-1))),
            Ok(Err(e)) => Err(anyhow!("{} step error: {}", name, e)),
            Err(_) => Err(anyhow!("{} step timed out after {:?}", name, self.config.max_build_time)),
        }
    }
    
    async fn collect_package(&self, recipe: &BuildRecipe) -> Result<Package> {
        // Read package metadata from .PKGINFO
        let pkginfo_path = self.pkg_dir.join(".PKGINFO");
        let pkginfo = fs::read_to_string(&pkginfo_path).await?;
        
        // Parse .PKGINFO (similar to desc parsing)
        let fields = self.parse_pkginfo(&pkginfo)?;
        
        // Create package ID
        let id = PackageId::new(
            recipe.pkgname.clone(),
            recipe.pkgver.clone(),
            recipe.arch[0], // Use first architecture
            recipe.pkgrel,
        );
        
        // Collect files
        let files = self.collect_files(&self.pkg_dir).await?;
        
        // Calculate checksums
        let (sha256, blake3) = self.calculate_checksums(&files).await?;
        
        Ok(Package {
            id,
            description: recipe.pkgdesc.clone(),
            license: recipe.license.join(", "),
            url: recipe.url.clone(),
            maintainer: "RetroOS Build System".to_string(),
            dependencies: recipe.depends.clone(),
            provides: recipe.provides.clone(),
            conflicts: recipe.conflicts.clone(),
            replaces: recipe.replaces.clone(),
            recommends: Vec::new(),
            suggests: Vec::new(),
            install_size: files.iter().map(|f| f.size).sum(),
            download_size: 0, // Calculated after compression
            sha256,
            blake3,
            signature: None,
            build_date: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),
            packager: "RetroOS Build System".to_string(),
            architecture: recipe.arch[0],
            files,
            scripts: Default::default(),
            backup_files: Vec::new(),
            changelog: None,
        })
    }
    
    fn parse_pkginfo(&self, content: &str) -> Result<HashMap<String, String>> {
        let mut fields = HashMap::new();
        for line in content.lines() {
            if let Some((key, value)) = line.split_once('=') {
                fields.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
        Ok(fields)
    }
    
    async fn collect_files(&self, root: &Path) -> Result<Vec<crate::types::FileEntry>> {
        let mut files = Vec::new();
        let mut entries = fs::read_dir(root).await?;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            let relative = path.strip_prefix(root).unwrap();
            
            if path.is_dir() {
                files.extend(Box::pin(self.collect_files(&path)).await?);
            } else if path.is_file() || path.symlink_metadata().is_ok() {
                let meta = entry.metadata().await?;
                let content = fs::read(&path).await?;
                let sha256 = format!("{:x}", sha2::Sha256::digest(&content));
                
                let is_symlink = path.symlink_metadata().is_ok() && fs::read_link(&path).await.is_ok();
                let symlink_target = if is_symlink {
                    Some(fs::read_link(&path).await?)
                } else {
                    None
                };
                
                files.push(crate::types::FileEntry {
                    path: relative.to_path_buf(),
                    size: meta.len(),
                    sha256,
                    mode: meta.permissions().mode() & 0o777,
                    owner: "root".to_string(),
                    group: "root".to_string(),
                    is_config: relative.starts_with("etc/"),
                    is_symlink,
                    symlink_target,
                });
            }
        }
        
        Ok(files)
    }
    
    async fn calculate_checksums(&self, files: &[crate::types::FileEntry]) -> Result<(String, String)> {
        use sha2::{Sha256, Digest};
        use blake3;
        
        let mut sha256 = Sha256::new();
        let mut blake3_hasher = blake3::Hasher::new();
        
        for file in files {
            let path = self.pkg_dir.join(&file.path);
            let content = fs::read(&path).await?;
            sha256.update(&content);
            blake3_hasher.update(&content);
        }
        
        Ok((
            format!("{:x}", sha256.finalize()),
            format!("{}", blake3_hasher.finalize()),
        ))
    }
    
    /// Clean up build artifacts
    pub fn clean(&self) -> Result<()> {
        if self.work_dir.exists() {
            std::fs::remove_dir_all(&self.work_dir)?;
        }
        std::fs::create_dir_all(&self.src_dir)?;
        std::fs::create_dir_all(&self.pkg_dir)?;
        std::fs::create_dir_all(&self.output_dir)?;
        Ok(())
    }
}

/// Build result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildResult {
    pub package: Package,
    pub build_time: Duration,
    pub output_path: PathBuf,
    pub log: String,
    pub success: bool,
}