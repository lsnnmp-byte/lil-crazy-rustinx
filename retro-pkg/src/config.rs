//! Configuration for RetroOS Package Manager

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Result;
use config::{Config, ConfigError, Environment, File, FileFormat};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub general: GeneralConfig,
    pub repositories: HashMap<String, RepositoryConfig>,
    pub build: BuildConfig,
    pub network: NetworkConfig,
    pub security: SecurityConfig,
    pub output: OutputConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub root_dir: PathBuf,
    pub db_path: PathBuf,
    pub cache_dir: PathBuf,
    pub log_level: String,
    pub parallel_downloads: usize,
    pub parallel_installs: usize,
    pub check_space: bool,
    pub min_free_space: u64, // bytes
    pub auto_clean: bool,
    pub clean_keep_versions: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub url: String,
    pub enabled: bool,
    pub priority: i32,
    pub signature_key: Option<String>,
    pub architectures: Vec<String>,
    pub mirror_list: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildConfig {
    pub build_dir: PathBuf,
    pub src_dir: PathBuf,
    pub pkg_dir: PathBuf,
    pub output_dir: PathBuf,
    pub max_build_time: Duration,
    pub max_memory: Option<u64>,
    pub make_jobs: usize,
    pub use_ccache: bool,
    pub ccache_dir: Option<PathBuf>,
    pub compression: CompressionType,
    pub compression_level: i32,
    pub sign_packages: bool,
    pub sign_key: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionType {
    Zstd,
    Gzip,
    Xz,
    Lz4,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub timeout: Duration,
    pub connect_timeout: Duration,
    pub max_redirects: usize,
    pub user_agent: String,
    pub proxy: Option<String>,
    pub no_proxy: Vec<String>,
    pub tls_verify: bool,
    pub ca_cert: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub verify_signatures: bool,
    pub require_signatures: bool,
    pub trusted_keys: Vec<String>,
    pub keyring: PathBuf,
    pub allow_insecure: bool,
    pub sandbox_builds: bool,
    pub sandbox_network: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    pub color: bool,
    pub progress_bar: bool,
    pub verbose: bool,
    pub quiet: bool,
    pub show_download_speed: bool,
    pub show_eta: bool,
    pub confirm_transactions: bool,
}

impl Default for Config {
    fn default() -> Self {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-pkg")
            .expect("Could not determine config directories");
        
        let mut repositories = HashMap::new();
        repositories.insert("core".to_string(), RepositoryConfig {
            url: "https://packages.retro-os.org/core".to_string(),
            enabled: true,
            priority: 10,
            signature_key: Some("retro-os-core@retro-os.org".to_string()),
            architectures: vec!["x86_64".to_string(), "aarch64".to_string(), "any".to_string()],
            mirror_list: None,
        });
        repositories.insert("extra".to_string(), RepositoryConfig {
            url: "https://packages.retro-os.org/extra".to_string(),
            enabled: true,
            priority: 5,
            signature_key: Some("retro-os-extra@retro-os.org".to_string()),
            architectures: vec!["x86_64".to_string(), "aarch64".to_string(), "any".to_string()],
            mirror_list: None,
        });
        repositories.insert("community".to_string(), RepositoryConfig {
            url: "https://packages.retro-os.org/community".to_string(),
            enabled: true,
            priority: 0,
            signature_key: Some("retro-os-community@retro-os.org".to_string()),
            architectures: vec!["x86_64".to_string(), "aarch64".to_string(), "any".to_string()],
            mirror_list: None,
        });
        
        Self {
            general: GeneralConfig {
                root_dir: PathBuf::from("/"),
                db_path: proj_dirs.data_dir().join("packages.db"),
                cache_dir: proj_dirs.cache_dir().to_path_buf(),
                log_level: "info".to_string(),
                parallel_downloads: 8,
                parallel_installs: 4,
                check_space: true,
                min_free_space: 100 * 1024 * 1024, // 100MB
                auto_clean: true,
                clean_keep_versions: 3,
            },
            repositories,
            build: BuildConfig {
                build_dir: proj_dirs.cache_dir().join("build"),
                src_dir: proj_dirs.cache_dir().join("src"),
                pkg_dir: proj_dirs.cache_dir().join("pkg"),
                output_dir: proj_dirs.data_dir().join("packages"),
                max_build_time: Duration::from_secs(3600),
                max_memory: Some(8 * 1024 * 1024 * 1024),
                make_jobs: num_cpus::get(),
                use_ccache: true,
                ccache_dir: Some(PathBuf::from("/var/cache/ccache")),
                compression: CompressionType::Zstd,
                compression_level: 3,
                sign_packages: false,
                sign_key: None,
            },
            network: NetworkConfig {
                timeout: Duration::from_secs(300),
                connect_timeout: Duration::from_secs(30),
                max_redirects: 10,
                user_agent: "retro-pkg/0.1".to_string(),
                proxy: None,
                no_proxy: vec!["localhost".to_string(), "127.0.0.1".to_string()],
                tls_verify: true,
                ca_cert: None,
            },
            security: SecurityConfig {
                verify_signatures: true,
                require_signatures: false,
                trusted_keys: Vec::new(),
                keyring: proj_dirs.data_dir().join("keyring.gpg"),
                allow_insecure: false,
                sandbox_builds: true,
                sandbox_network: false,
            },
            output: OutputConfig {
                color: true,
                progress_bar: true,
                verbose: false,
                quiet: false,
                show_download_speed: true,
                show_eta: true,
                confirm_transactions: true,
            },
        }
    }
}

impl Config {
    pub fn load(config_path: &Option<PathBuf>) -> Result<Self> {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-pkg")
            .expect("Could not determine config directories");
        
        let config_dir = proj_dirs.config_dir();
        std::fs::create_dir_all(config_dir)?;
        
        let default_config_file = config_dir.join("config.toml");
        let config_file = config_path.clone().unwrap_or(default_config_file);
        
        let mut builder = Config::builder()
            .add_source(File::from(config_file).required(false))
            .add_source(Environment::with_prefix("RETRO_PKG").separator("__"));
        
        // Set defaults
        let defaults = Self::default();
        let defaults_toml = toml::to_string(&defaults)?;
        for (key, value) in toml::from_str::<toml::Value>(&defaults_toml)?.as_table().unwrap() {
            builder = builder.set_default(key, value.clone())?;
        }
        
        let config = builder.build()?;
        let mut cfg: Config = config.try_deserialize()?;
        
        // Ensure directories exist
        std::fs::create_dir_all(&cfg.general.db_path.parent().unwrap())?;
        std::fs::create_dir_all(&cfg.general.cache_dir)?;
        std::fs::create_dir_all(&cfg.build.build_dir)?;
        std::fs::create_dir_all(&cfg.build.src_dir)?;
        std::fs::create_dir_all(&cfg.build.pkg_dir)?;
        std::fs::create_dir_all(&cfg.build.output_dir)?;
        std::fs::create_dir_all(&cfg.security.keyring.parent().unwrap())?;
        
        Ok(cfg)
    }
    
    pub fn save(&self) -> Result<()> {
        let proj_dirs = ProjectDirs::from("org", "RetroOS", "retro-pkg")
            .expect("Could not determine config directories");
        
        let config_file = proj_dirs.config_dir().join("config.toml");
        let toml = toml::to_string_pretty(self)?;
        std::fs::write(config_file, toml)?;
        Ok(())
    }
}