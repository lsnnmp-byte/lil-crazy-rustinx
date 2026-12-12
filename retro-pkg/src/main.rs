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

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::{EnvFilter, fmt};

use retro_pkg::{
    cli::{self, Cli, Commands},
    config::Config,
    database::PackageDatabase,
    repository::RepositoryManager,
    resolver::DependencyResolver,
    transaction::TransactionManager,
    sandbox::BuildSandbox,
    types::{Package, PackageId, Version, Architecture},
};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .compact()
        .init();

    let cli = Cli::parse();
    let config = Config::load(&cli.config)?;

    match cli.command {
        Commands::Install(args) => cli::install::execute(config, args).await,
        Commands::Remove(args) => cli::remove::execute(config, args).await,
        Commands::Update(args) => cli::update::execute(config, args).await,
        Commands::Upgrade(args) => cli::upgrade::execute(config, args).await,
        Commands::Search(args) => cli::search::execute(config, args).await,
        Commands::Info(args) => cli::info::execute(config, args).await,
        Commands::List(args) => cli::list::execute(config, args).await,
        Commands::Repo(args) => cli::repo::execute(config, args).await,
        Commands::Build(args) => cli::build::execute(config, args).await,
        Commands::Sign(args) => cli::sign::execute(config, args).await,
        Commands::Verify(args) => cli::verify::execute(config, args).await,
        Commands::Clean(args) => cli::clean::execute(config, args).await,
        Commands::Doctor(args) => cli::doctor::execute(config, args).await,
        Commands::Completion(args) => cli::completion::execute(args),
    }
}