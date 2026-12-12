//! Core types for RetroOS Package Manager

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    str::FromStr,
};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

/// Package identifier (name + version + architecture)
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PackageId {
    pub name: String,
    pub version: Version,
    pub architecture: Architecture,
    pub build: u32,
}

impl PackageId {
    pub fn new(name: String, version: Version, architecture: Architecture, build: u32) -> Self {
        Self { name, version, architecture, build }
    }
    
    pub fn full_name(&self) -> String {
        format!("{}-{}-{}-{}", self.name, self.version, self.architecture, self.build)
    }
    
    pub fn short_name(&self) -> String {
        format!("{}-{}", self.name, self.version)
    }
}

impl std::fmt::Display for PackageId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.full_name())
    }
}

impl FromStr for PackageId {
    type Err = anyhow::Error;
    
    fn from_str(s: &str) -> Result<Self> {
        // Parse: name-version-arch-build
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() < 4 {
            return Err(anyhow!("Invalid package ID format"));
        }
        
        let build = parts.last().unwrap().parse()?;
        let arch = Architecture::from_str(parts[parts.len() - 2])?;
        let version = Version::parse(parts[parts.len() - 3])?;
        let name = parts[..parts.len() - 3].join("-");
        
        Ok(Self { name, version, architecture: arch, build })
    }
}

/// Semantic version with epoch support
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Version {
    pub epoch: u32,
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub pre_release: Option<String>,
    pub build_metadata: Option<String>,
}

impl Version {
    pub fn parse(s: &str) -> Result<Self> {
        // Parse epoch:version
        let (epoch, version) = if let Some((e, v)) = s.split_once(':') {
            (e.parse()?, v)
        } else {
            (0, s)
        };
        
        // Split version into components
        let parts: Vec<&str> = version.split('.').collect();
        if parts.len() < 2 {
            return Err(anyhow!("Invalid version format"));
        }
        
        let major = parts[0].parse()?;
        let minor = parts[1].parse()?;
        let patch = if parts.len() > 2 {
            // Handle pre-release suffix
            let patch_part = parts[2];
            if let Some((p, pre)) = patch_part.split_once(['-', '+']) {
                (p.parse()?, Some(pre.to_string()))
            } else {
                (patch_part.parse()?, None)
            }
        } else {
            (0, None)
        };
        
        // Handle build metadata
        let build_metadata = if let Some(idx) = version.find('+') {
            Some(version[idx + 1..].to_string())
        } else {
            None
        };
        
        Ok(Self {
            epoch,
            major,
            minor,
            patch,
            pre_release: None,
            build_metadata,
        })
    }
    
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering {
        // Compare epoch
        self.epoch.cmp(&other.epoch)
            // Compare major.minor.patch
            .then_with(|| (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch)))
            // Pre-release < release
            .then_with(|| match (&self.pre_release, &other.pre_release) {
                (None, None) => std::cmp::Ordering::Equal,
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.epoch > 0 {
            write!(f, "{}:", self.epoch)?;
        }
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre_release {
            write!(f, "-{}", pre)?;
        }
        if let Some(build) = &self.build_metadata {
            write!(f, "+{}", build)?;
        }
        Ok(())
    }
}

impl std::cmp::PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.compare(other))
    }
}

impl std::cmp::Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.compare(other)
    }
}

/// Supported architectures
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Architecture {
    X86_64,
    Aarch64,
    Armv7,
    Riscv64,
    Loongarch64,
    Ppc64le,
    S390x,
    Any,
}

impl Architecture {
    pub fn current() -> Self {
        #[cfg(target_arch = "x86_64")]
        return Architecture::X86_64;
        #[cfg(target_arch = "aarch64")]
        return Architecture::Aarch64;
        #[cfg(target_arch = "arm")]
        return Architecture::Armv7;
        #[cfg(target_arch = "riscv64")]
        return Architecture::Riscv64;
        #[cfg(target_arch = "loongarch64")]
        return Architecture::Loongarch64;
        #[cfg(target_arch = "powerpc64")]
        return Architecture::Ppc64le;
        #[cfg(target_arch = "s390x")]
        return Architecture::S390x;
        #[cfg(not(any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "loongarch64",
            target_arch = "powerpc64",
            target_arch = "s390x"
        )))]
        return Architecture::Any;
    }
    
    pub fn is_compatible(&self, other: Architecture) -> bool {
        *self == other || *self == Architecture::Any || other == Architecture::Any
    }
}

impl std::fmt::Display for Architecture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Architecture::X86_64 => write!(f, "x86_64"),
            Architecture::Aarch64 => write!(f, "aarch64"),
            Architecture::Armv7 => write!(f, "armv7"),
            Architecture::Riscv64 => write!(f, "riscv64"),
            Architecture::Loongarch64 => write!(f, "loongarch64"),
            Architecture::Ppc64le => write!(f, "ppc64le"),
            Architecture::S390x => write!(f, "s390x"),
            Architecture::Any => write!(f, "any"),
        }
    }
}

impl FromStr for Architecture {
    type Err = anyhow::Error;
    
    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "x86_64" | "amd64" => Ok(Architecture::X86_64),
            "aarch64" | "arm64" => Ok(Architecture::Aarch64),
            "armv7" | "armhf" => Ok(Architecture::Armv7),
            "riscv64" => Ok(Architecture::Riscv64),
            "loongarch64" => Ok(Architecture::Loongarch64),
            "ppc64le" | "powerpc64le" => Ok(Architecture::Ppc64le),
            "s390x" => Ok(Architecture::S390x),
            "any" => Ok(Architecture::Any),
            _ => Err(anyhow!("Unknown architecture: {}", s)),
        }
    }
}

/// Dependency specification
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Dependency {
    pub name: String,
    pub version_req: VersionReq,
    pub architecture: Option<Architecture>,
    pub optional: bool,
    pub repository: Option<String>,
}

impl Dependency {
    pub fn new(name: String, version_req: VersionReq) -> Self {
        Self {
            name,
            version_req,
            architecture: None,
            optional: false,
            repository: None,
        }
    }
    
    pub fn with_arch(mut self, arch: Architecture) -> Self {
        self.architecture = Some(arch);
        self
    }
    
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
    
    pub fn from_repo(mut self, repo: String) -> Self {
        self.repository = Some(repo);
        self
    }
}

/// Version requirement specifier
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VersionReq {
    Any,
    Exact(Version),
    Range {
        min: Option<Version>,
        max: Option<Version>,
        include_min: bool,
        include_max: bool,
    },
    Caret(Version),  // ^1.2.3 = >=1.2.3 <2.0.0
    Tilde(Version),  // ~1.2.3 = >=1.2.3 <1.3.0
    Wildcard,        // *
}

impl VersionReq {
    pub fn matches(&self, version: &Version) -> bool {
        match self {
            VersionReq::Any | VersionReq::Wildcard => true,
            VersionReq::Exact(v) => v == version,
            VersionReq::Range { min, max, include_min, include_max } => {
                let min_ok = min.as_ref().map_or(true, |m| {
                    if *include_min { version >= m } else { version > m }
                });
                let max_ok = max.as_ref().map_or(true, |m| {
                    if *include_max { version <= m } else { version < m }
                });
                min_ok && max_ok
            }
            VersionReq::Caret(v) => {
                // ^1.2.3 => >=1.2.3 <2.0.0
                // ^0.2.3 => >=0.2.3 <0.3.0
                // ^0.0.3 => >=0.0.3 <0.0.4
                if version < v {
                    return false;
                }
                let next_major = Version {
                    epoch: v.epoch,
                    major: v.major + 1,
                    minor: 0,
                    patch: 0,
                    pre_release: None,
                    build_metadata: None,
                };
                let next_minor = Version {
                    epoch: v.epoch,
                    major: v.major,
                    minor: v.minor + 1,
                    patch: 0,
                    pre_release: None,
                    build_metadata: None,
                };
                
                if v.major == 0 {
                    if v.minor == 0 {
                        version < &next_minor
                    } else {
                        version < &next_minor
                    }
                } else {
                    version < &next_major
                }
            }
            VersionReq::Tilde(v) => {
                // ~1.2.3 => >=1.2.3 <1.3.0
                // ~1.2 => >=1.2.0 <1.3.0
                if version < v {
                    return false;
                }
                let next = Version {
                    epoch: v.epoch,
                    major: v.major,
                    minor: v.minor + 1,
                    patch: 0,
                    pre_release: None,
                    build_metadata: None,
                };
                version < &next
            }
        }
    }
    
    pub fn parse(s: &str) -> Result<Self> {
        if s == "*" || s == "any" {
            return Ok(VersionReq::Any);
        }
        
        if let Some(rest) = s.strip_prefix('^') {
            return Ok(VersionReq::Caret(Version::parse(rest)?));
        }
        
        if let Some(rest) = s.strip_prefix('~') {
            return Ok(VersionReq::Tilde(Version::parse(rest)?));
        }
        
        if let Some(rest) = s.strip_prefix('=') {
            return Ok(VersionReq::Exact(Version::parse(rest)?));
        }
        
        // Range: >=1.0.0,<2.0.0 or 1.0.0 - 2.0.0
        if s.contains(',') || s.contains(" - ") {
            let parts: Vec<&str> = s.split([',', '-']).map(|s| s.trim()).collect();
            if parts.len() == 2 {
                let (min, min_incl) = parse_bound(parts[0])?;
                let (max, max_incl) = parse_bound(parts[1])?;
                return Ok(VersionReq::Range {
                    min: Some(min),
                    max: Some(max),
                    include_min: min_incl,
                    include_max: max_incl,
                });
            }
        }
        
        // Single version = exact
        Ok(VersionReq::Exact(Version::parse(s)?))
    }
}

fn parse_bound(s: &str) -> Result<(Version, bool)> {
    if let Some(rest) = s.strip_prefix(">=") {
        Ok((Version::parse(rest)?, true))
    } else if let Some(rest) = s.strip_prefix(">") {
        Ok((Version::parse(rest)?, false))
    } else if let Some(rest) = s.strip_prefix("<=") {
        Ok((Version::parse(rest)?, true))
    } else if let Some(rest) = s.strip_prefix("<") {
        Ok((Version::parse(rest)?, false))
    } else {
        Ok((Version::parse(s)?, true))
    }
}

impl std::fmt::Display for VersionReq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VersionReq::Any => write!(f, "*"),
            VersionReq::Exact(v) => write!(f, "={}", v),
            VersionReq::Range { min, max, include_min, include_max } => {
                if let Some(m) = min {
                    write!(f, "{}{}", if *include_min { ">=" } else { ">" }, m)?;
                }
                if let Some(m) = max {
                    if min.is_some() { write!(f, ", ")?; }
                    write!(f, "{}{}", if *include_max { "<=" } else { "<" }, m)?;
                }
                Ok(())
            }
            VersionReq::Caret(v) => write!(f, "^{}", v),
            VersionReq::Tilde(v) => write!(f, "~{}", v),
            VersionReq::Wildcard => write!(f, "*"),
        }
    }
}

/// Package metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub id: PackageId,
    pub description: String,
    pub license: String,
    pub url: String,
    pub maintainer: String,
    pub dependencies: Vec<Dependency>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
    pub recommends: Vec<Dependency>,
    pub suggests: Vec<Dependency>,
    pub install_size: u64,
    pub download_size: u64,
    pub sha256: String,
    pub blake3: String,
    pub signature: Option<String>,
    pub build_date: u64,
    pub packager: String,
    pub architecture: Architecture,
    pub files: Vec<FileEntry>,
    pub scripts: PackageScripts,
    pub backup_files: Vec<PathBuf>,
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    pub mode: u32,
    pub owner: String,
    pub group: String,
    pub is_config: bool,
    pub is_symlink: bool,
    pub symlink_target: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackageScripts {
    pub pre_install: Option<String>,
    pub post_install: Option<String>,
    pub pre_remove: Option<String>,
    pub post_remove: Option<String>,
    pub pre_upgrade: Option<String>,
    pub post_upgrade: Option<String>,
}

/// Repository metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub priority: i32,
    pub signature_key: Option<String>,
    pub architectures: Vec<Architecture>,
    pub last_sync: Option<u64>,
    pub packages: HashMap<String, Vec<Package>>, // name -> versions
}

/// Transaction for atomic operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub timestamp: u64,
    pub operations: Vec<TransactionOp>,
    pub status: TransactionStatus,
    pub rollback_data: Option<RollbackData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransactionOp {
    Install { package: PackageId, repo: String },
    Remove { package: PackageId },
    Upgrade { from: PackageId, to: PackageId, repo: String },
    Downgrade { from: PackageId, to: PackageId, repo: String },
    Reinstall { package: PackageId, repo: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransactionStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackData {
    pub installed_files: HashMap<PathBuf, Vec<u8>>,
    pub removed_files: Vec<PathBuf>,
    pub modified_configs: HashMap<PathBuf, Vec<u8>>,
    pub database_snapshot: Vec<u8>,
}

/// Build recipe (similar to PKGBUILD)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildRecipe {
    pub pkgname: String,
    pub pkgver: Version,
    pub pkgrel: u32,
    pub pkgdesc: String,
    pub url: String,
    pub license: Vec<String>,
    pub arch: Vec<Architecture>,
    pub depends: Vec<Dependency>,
    pub makedepends: Vec<Dependency>,
    pub checkdepends: Vec<Dependency>,
    pub optdepends: Vec<(Dependency, String)>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
    pub source: Vec<Source>,
    pub noextract: Vec<String>,
    pub sha256sums: Vec<String>,
    pub blake3sums: Vec<String>,
    pub validpgpkeys: Vec<String>,
    pub prepare: Option<String>,
    pub build: String,
    pub check: Option<String>,
    pub package: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub url: String,
    pub dest: Option<String>,
    pub extract: bool,
}

/// Installation result
#[derive(Debug, Clone)]
pub struct InstallResult {
    pub package: PackageId,
    pub files_installed: usize,
    pub bytes_written: u64,
    pub scripts_run: Vec<String>,
    pub warnings: Vec<String>,
}

/// Search result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub package: PackageId,
    pub description: String,
    pub repository: String,
    pub installed: bool,
    pub matched_terms: Vec<String>,
}

/// Package database statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseStats {
    pub total_packages: usize,
    pub installed_packages: usize,
    pub total_size: u64,
    pub repos: usize,
    pub broken_packages: Vec<PackageId>,
}