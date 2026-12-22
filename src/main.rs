use clap::Parser;
mod charts;
mod docker;
mod error;
mod extra;
mod git;
mod metablock;
#[cfg(test)]
mod reference;
mod repo;
mod self_update;
mod settings;
mod system;
mod tools;
mod utils;
use tracing_subscriber::{EnvFilter, prelude::*};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)] // Command config
enum CliArgs {
    /// Show the settings in use
    ///
    /// The settings are read from `rops.toml` and from environment variables,
    /// and the ones set in neither have a default. This shows the result, so it
    /// is the first thing to run when a command does not do what you expect.
    /// The GitHub token is masked.
    Settings {
        /// Output raw JSON instead of a table
        #[arg(long, action = clap::ArgAction::SetTrue)]
        raw: bool,
    },
    /// Build and push Docker images
    ///
    /// The images of a repository are built from `<name>.dockerfile` files kept
    /// in one directory, and pushed to one registry. The tag comes from git, so
    /// an image can always be traced to the commit it was built from:
    /// `<branch>-<sha>` on the default branch, and `branch-<sha>` on any other.
    ///
    /// An image for both amd64 and arm64 takes three steps: `build` and `push
    /// --arch` on a machine of each architecture, then `manifest` once to join
    /// the two under one tag.
    ///
    /// The registry, the directory and the prefixes are in the `[docker]`
    /// section of `rops.toml`.
    #[command(subcommand)]
    Docker(docker::DockerCommand),
    /// Deploy Helm charts to Kubernetes
    ///
    /// The charts of a repository are listed in one yaml file, each with its
    /// Helm chart, its repository and its namespace. Deploying one by its name
    /// then takes a single command, the same on your machine and in a pipeline,
    /// with no Helm options to remember.
    ///
    /// `rops` connects to the EKS cluster of the environment, collects the
    /// values and the encrypted secrets of the environment and of the chart,
    /// and runs `helm upgrade --install`. A chart can also have a Metablock
    /// block, which puts the deployed service on a public domain.
    ///
    /// The clusters and the location of the files are in the `[charts]` section
    /// of `rops.toml`.
    #[command(subcommand)]
    Charts(charts::ChartsCommand),
    /// Publish websites and run services on Metablock
    ///
    /// Metablock (https://metablock.io) is a cloud platform that serves your
    /// websites and runs your services. These commands manage three of its
    /// parts from files kept in your repository. A block is one website or
    /// service at an address of your domain. An application is a service run
    /// from a container image on a Metablock server. An html bundle is the
    /// files of a website, deployed to an html block.
    ///
    /// They use the REST API (https://api.metablock.io/v1/docs) with the API
    /// key in `METABLOCK_API_TOKEN`. A GitHub Actions workflow with the
    /// `id-token: write` permission needs no key, it signs in with its own
    /// identity.
    ///
    /// The space and the organization are in the `[blocks]` section of
    /// `rops.toml`. The documentation (https://docs.metablock.io) explains what
    /// spaces, blocks, servers and applications are.
    #[command(subcommand)]
    Metablock(metablock::MetablockCommand),
    /// Show the git state of the repository and release a new version
    ///
    /// `info` shows what `rops` takes from git, which decides the tags of the
    /// Docker images. `update-version` sets the version of the project, commits
    /// it and pushes its tag.
    #[command(subcommand)]
    Repo(repo::RepoCommand),
    /// Update rops to its latest release
    ///
    /// It downloads the latest release from GitHub for the architecture of the
    /// machine and replaces the running executable with it. Set `GITHUB_TOKEN`
    /// to avoid the rate limits of the GitHub API.
    SelfUpdate,
    /// Install and update the command line tools used in operations
    ///
    /// `rops` runs tools such as `helm`, `kubectl` and `sops`. These commands
    /// download them from their official releases into `$HOME/bin`, so a new
    /// machine or a pipeline can be set up without a package manager.
    #[command(subcommand)]
    Tools(tools::ToolsCommand),
    /// Small utilities which fit nowhere else
    #[command(subcommand)]
    Extra(extra::ExtraCommand),
}

fn main() {
    dotenv::from_path(".env").ok();
    // Initialize logger with default info level if RUST_LOG is not set
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    // run the application
    if let Err(err) = run_app() {
        log::error!("Error: {}", err);
        std::process::exit(1);
    };
}

fn run_app() -> error::RopsResult<()> {
    // Read configuration file
    let config_name = std::env::var("ROPS_CONFIG").unwrap_or_else(|_| "rops.toml".to_string());
    let settings = settings::Settings::load(&config_name);

    let app = CliArgs::parse();
    match app {
        CliArgs::Settings { raw: true } => match serde_json::to_string_pretty(&settings) {
            Ok(pretty_settings) => {
                println!("{}", pretty_settings);
                Ok(())
            }
            Err(err) => Err(format!("Failed to serialize settings: {}", err).into()),
        },
        CliArgs::Settings { raw: false } => {
            println!("{}", settings.table()?);
            Ok(())
        }
        CliArgs::Docker(docker) => docker.run(&settings),
        CliArgs::Charts(charts) => charts.run(&settings),
        CliArgs::Metablock(metablock) => metablock.run(&settings),
        CliArgs::Repo(repo) => repo.run(&settings),
        CliArgs::SelfUpdate => self_update::self_update(&settings),
        CliArgs::Tools(tools) => tools.run(&settings),
        CliArgs::Extra(extra) => extra.run(&settings),
    }
}
