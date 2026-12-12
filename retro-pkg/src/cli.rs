//! CLI module for RetroOS Package Manager

pub mod install;
pub mod remove;
pub mod update;
pub mod upgrade;
pub mod search;
pub mod info;
pub mod list;
pub mod repo;
pub mod build;
pub mod sign;
pub mod verify;
pub mod clean;
pub mod doctor;
pub mod completion;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::config::Config;

#[derive(Parser)]
#[command(name = "retro-pkg")]
#[command(about = "RetroOS Package Manager - Fast, secure, dependency-resolving")]
#[command(version, long_about = None)]
pub struct Cli {
    #[arg(short, long, global = true, help = "Config file path")]
    pub config: Option<PathBuf>,
    
    #[arg(short, long, global = true, help = "Verbose output")]
    pub verbose: bool,
    
    #[arg(short, long, global = true, help = "Quiet output")]
    pub quiet: bool,
    
    #[arg(short, long, global = true, help = "No color output")]
    pub no_color: bool,
    
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Install packages
    Install(InstallArgs),
    
    /// Remove packages
    Remove(RemoveArgs),
    
    /// Update package databases
    Update(UpdateArgs),
    
    /// Upgrade all packages
    Upgrade(UpgradeArgs),
    
    /// Search for packages
    Search(SearchArgs),
    
    /// Show package information
    Info(InfoArgs),
    
    /// List installed packages
    List(ListArgs),
    
    /// Repository management
    Repo(RepoArgs),
    
    /// Build package from recipe
    Build(BuildArgs),
    
    /// Sign package
    Sign(SignArgs),
    
    /// Verify package
    Verify(VerifyArgs),
    
    /// Clean cache
    Clean(CleanArgs),
    
    /// System health check
    Doctor(DoctorArgs),
    
    /// Generate shell completions
    Completion(CompletionArgs),
}

#[derive(clap::Args)]
pub struct InstallArgs {
    #[arg(help = "Package names to install")]
    pub packages: Vec<String>,
    
    #[arg(short, long, help = "Install as dependency (not explicit)")]
    pub as_deps: bool,
    
    #[arg(short, long, help = "Skip dependency resolution")]
    pub nodeps: bool,
    
    #[arg(short, long, help = "Force reinstall")]
    pub force: bool,
    
    #[arg(long, help = "Download only, don't install")]
    pub download_only: bool,
    
    #[arg(long, help = "Ignore package conflicts")]
    pub ignore_conflicts: bool,
    
    #[arg(long, help = "Repository to install from")]
    pub repo: Option<String>,
}

#[derive(clap::Args)]
pub struct RemoveArgs {
    #[arg(help = "Package names to remove")]
    pub packages: Vec<String>,
    
    #[arg(short, long, help = "Remove dependencies that are no longer needed")]
    pub cascade: bool,
    
    #[arg(short, long, help = "Remove configuration files")]
    pub purge: bool,
    
    #[arg(long, help = "Skip dependency checks")]
    pub nodeps: bool,
}

#[derive(clap::Args)]
pub struct UpdateArgs {
    #[arg(help = "Specific repositories to update")]
    pub repos: Vec<String>,
    
    #[arg(short, long, help = "Force update even if recent")]
    pub force: bool,
}

#[derive(clap::Args)]
pub struct UpgradeArgs {
    #[arg(help = "Specific packages to upgrade")]
    pub packages: Vec<String>,
    
    #[arg(short, long, help = "Only download, don't install")]
    pub download_only: bool,
    
    #[arg(long, help = "Ignore held packages")]
    pub ignore_hold: bool,
}

#[derive(clap::Args)]
pub struct SearchArgs {
    #[arg(help = "Search query")]
    pub query: String,
    
    #[arg(short, long, help = "Search in descriptions")]
    pub description: bool,
    
    #[arg(short, long, help = "Show only installed packages")]
    pub installed: bool,
    
    #[arg(long, help = "Repository to search")]
    pub repo: Option<String>,
}

#[derive(clap::Args)]
pub struct InfoArgs {
    #[arg(help = "Package name")]
    pub package: String,
    
    #[arg(long, help = "Show files")]
    pub files: bool,
    
    #[arg(long, help = "Show dependencies")]
    pub deps: bool,
    
    #[arg(long, help = "Repository to query")]
    pub repo: Option<String>,
}

#[derive(clap::Args)]
pub struct ListArgs {
    #[arg(short, long, help = "Show explicitly installed packages")]
    pub explicit: bool,
    
    #[arg(short, long, help = "Show packages installed as dependencies")]
    pub deps: bool,
    
    #[arg(long, help = "Show foreign packages (not in repos)")]
    pub foreign: bool,
    
    #[arg(long, help = "Show orphaned packages")]
    pub orphans: bool,
}

#[derive(clap::Args)]
pub struct RepoArgs {
    #[command(subcommand)]
    pub action: RepoAction,
}

#[derive(Subcommand)]
pub enum RepoAction {
    /// Add a repository
    Add { name: String, url: String, #[arg(long)] signature_key: Option<String> },
    
    /// Remove a repository
    Remove { name: String },
    
    /// List repositories
    List,
    
    /// Enable a repository
    Enable { name: String },
    
    /// Disable a repository
    Disable { name: String },
    
    /// Set repository priority
    Priority { name: String, priority: i32 },
}

#[derive(clap::Args)]
pub struct BuildArgs {
    #[arg(help = "Recipe file (retrobuild.toml)")]
    pub recipe: PathBuf,
    
    #[arg(short, long, help = "Output directory")]
    pub output: Option<PathBuf>,
    
    #[arg(long, help = "Clean after build")]
    pub clean: bool,
    
    #[arg(long, help = "Sign package")]
    pub sign: bool,
}

#[derive(clap::Args)]
pub struct SignArgs {
    #[arg(help = "Package file to sign")]
    pub package: PathBuf,
    
    #[arg(short, long, help = "Key ID to sign with")]
    pub key: String,
}

#[derive(clap::Args)]
pub struct VerifyArgs {
    #[arg(help = "Package file to verify")]
    pub package: PathBuf,
    
    #[arg(long, help = "Verify signature")]
    pub signature: bool,
    
    #[arg(long, help = "Verify checksums")]
    pub checksums: bool,
}

#[derive(clap::Args)]
pub struct CleanArgs {
    #[arg(long, help = "Clean download cache")]
    pub downloads: bool,
    
    #[arg(long, help = "Clean build cache")]
    pub builds: bool,
    
    #[arg(long, help = "Clean package cache")]
    pub packages: bool,
    
    #[arg(long, help = "Maximum age in days")]
    pub max_age: Option<u32>,
}

#[derive(clap::Args)]
pub struct DoctorArgs {
    #[arg(long, help = "Fix issues automatically")]
    pub fix: bool,
}

#[derive(clap::Args)]
pub struct CompletionArgs {
    #[arg(help = "Shell to generate completions for")]
    pub shell: clap_complete::Shell,
}