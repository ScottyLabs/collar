mod api;
mod auth;
mod completion;
mod input;
mod kennel;
mod logs;
mod pr_args;
mod projects;
mod pull_requests;
mod repositories;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use self::api::ApiArgs;
use self::auth::AuthCommand;
use self::completion::CompletionShell;
use self::kennel::KennelCommand;
use self::logs::LogsCommand;
use self::pr_args::PrCommand;
use self::projects::{ContextCommand, GovernanceCommand};
use self::repositories::RepoCommand;
use crate::auth::api;
use crate::config::Config;
use crate::source::Sources;
use crate::{changelog, config, doctor, environment, rfc};

#[derive(Parser)]
#[command(
    version,
    about = "ScottyLabs development workflows from your terminal",
    long_about = "Review Forgejo pull requests, inspect CI and previews, find project documentation, and run local development tools.",
    after_help = "Examples:\n  collar auth login\n  collar pr list -R ScottyLabs/collar\n  collar pr review 42 --approve\n  collar docs search secrets\n  collar check --all\n\nUse collar <command> --help for arguments and examples.\nDocumentation: https://docs.collar.scottylabs.org"
)]
pub struct Cli {
    /// Forge origin; defaults to git.cmu.dev or the Git remote.
    #[arg(long, global = true, env = "COLLAR_HOST")]
    host: Option<String>,
    /// Select REPO, OWNER/REPO, or HOST/OWNER/REPO; default owner: ScottyLabs.
    #[arg(short = 'R', long, global = true)]
    repo: Option<String>,
    /// Use a specific nonsecret settings file.
    #[arg(
        long,
        global = true,
        env = "COLLAR_CONFIG",
        conflicts_with = "no_config"
    )]
    config: Option<PathBuf>,
    /// Override the user cache directory for source snapshots and cached API reads.
    #[arg(long, global = true, env = "COLLAR_CACHE_DIR")]
    cache_dir: Option<PathBuf>,
    /// Fetch API reads without reusing a response, then update the cache.
    #[arg(long, global = true)]
    refresh: bool,
    /// Ignore saved settings for reproducible automation.
    #[arg(long, global = true)]
    no_config: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show or install Collar's bundled agent skill.
    #[command(
        after_long_help = "Examples:\n  collar skill\n  collar skill install\n  collar skill install --agent claude\n  collar skill install --force\n\nThe skill ships with this binary and needs no network access. Installation defaults to Codex's user skill directory. Reinstall after updating Collar; --force explicitly replaces a different installed version."
    )]
    Skill {
        #[command(subcommand)]
        command: Option<crate::skill::Command>,
    },
    /// Show your review requests, authored PRs, and assigned issues across the forge.
    #[command(
        after_long_help = "Examples:\n  collar status\n  collar status --owner ScottyLabs\n  collar status --interactive\n  collar status --json reviewRequests\n\nRequires sign-in. Shows up to --limit recently updated open items in each category. This is a host-wide inbox; use --owner to narrow it, rather than -R. CI checks remain available through pr checks and actions commands."
    )]
    Status(crate::status::Args),
    /// Serve Collar tools to MCP clients over stdio.
    #[command(
        after_long_help = "Examples:\n  collar mcp\n  collar mcp --allow-writes\n  collar -R terrier mcp\n\nSpeaks the Model Context Protocol on stdin and stdout for clients that cannot run shell commands. Tools run this binary with --json and share its credentials and validation. Read-only tools are exposed by default; --allow-writes adds PR authoring and reviews, issue authoring, and issue label updates. -R sets the default repository for repository tools."
    )]
    Mcp(crate::mcp::Args),
    /// Read and search canonical ScottyLabs documentation.
    #[command(
        after_long_help = "Examples:\n  collar docs search secrets\n  collar docs list --service kennel"
    )]
    Docs {
        #[command(subcommand)]
        command: crate::docs::Command,
    },
    /// Generate shell completions.
    #[command(
        after_long_help = "Examples:\n  collar completion bash\n  collar completion nushell\n\nSave or source the generated script using your shell's completion setup. Regenerate it after updating Collar."
    )]
    Completion {
        #[arg(value_enum)]
        shell: CompletionShell,
    },
    /// Work with Forgejo issues.
    #[command(
        after_long_help = "Examples:\n  collar issue list\n  collar issue list --label type/bug --label urgency/high\n  collar issue create --title 'Preview times out' --body 'Steps to reproduce...' --label type/bug\n  collar issue edit 54 --add-label stage/in-progress --remove-label stage/todo\n\nLabel names match repository labels, then organization labels. Unknown names fail before any request that lists or changes issues."
    )]
    Issue {
        #[command(subcommand)]
        command: crate::issues::IssueCommand,
    },
    /// Manage repository labels.
    #[command(
        after_long_help = "Examples:\n  collar label list\n  collar label create --name bug --color ff0000"
    )]
    Label {
        #[command(subcommand)]
        command: crate::issues::LabelCommand,
    },
    /// Inspect and manage repository releases.
    #[command(after_long_help = "Examples:\n  collar release list\n  collar release view v0.1.0")]
    Release {
        #[command(subcommand)]
        command: crate::releases::Command,
    },
    /// Inspect Forgejo Actions runs.
    #[command(after_long_help = "Examples:\n  collar actions list\n  collar actions jobs 123")]
    Actions {
        #[command(subcommand)]
        command: crate::actions::RunCommand,
    },
    /// Inspect or dispatch existing workflows.
    #[command(
        after_long_help = "Examples:\n  collar workflow dispatch ci.yml --ref main --field mode=fast"
    )]
    Workflow {
        #[command(subcommand)]
        command: crate::actions::WorkflowCommand,
    },
    /// Read ScottyLabs changelogs and tech-lead announcements.
    #[command(
        after_long_help = "Examples:\n  collar changelog view kennel\n  collar changelog updates"
    )]
    Changelog {
        #[command(subcommand)]
        command: changelog::Command,
    },
    /// Check or update project secrets through secretspec.
    #[command(
        after_long_help = "Examples:\n  collar secrets check --profile dev\n  collar secrets set JWT_SECRET --profile dev"
    )]
    Secrets {
        #[command(subcommand)]
        command: environment::SecretCommand,
    },
    /// Run project shells, commands, and local processes through nix develop
    #[command(
        after_long_help = "Examples:\n  collar dev shell\n  collar dev run -- cargo test\n  collar dev up"
    )]
    Dev {
        #[command(subcommand)]
        command: environment::DevCommand,
    },
    /// Run repository hooks inside the project's development shell.
    #[command(
        after_long_help = "Examples:\n  collar check\n  collar check --all\n  collar check treefmt --files src/main.rs\n\nRuns prek in the project development shell. No governance or secrets preflight is required; tool output and exit status are preserved."
    )]
    Check(environment::CheckArgs),
    /// Search RFCs or create a draft.
    Rfc(rfc::Args),
    /// Diagnose local setup and ScottyLabs login readiness.
    #[command(
        after_long_help = "Examples:\n  collar doctor\n  collar doctor --offline --json\n\nPrints the full setup report before returning failure. Offline mode skips network probes and reads cached sources. Secret values are never resolved."
    )]
    Doctor(doctor::Args),
    /// Connect the selected repository to its ScottyLabs project.
    #[command(
        after_long_help = "Examples:\n  collar project view -R ScottyLabs/collar\n  collar project select"
    )]
    Project {
        #[command(subcommand)]
        command: ContextCommand,
    },
    /// Manage nonsecret user defaults.
    #[command(
        after_long_help = "Examples:\n  collar config get\n  collar config set host git.cmu.dev"
    )]
    Config {
        #[command(subcommand)]
        command: config::Command,
    },
    /// Sign in to Forgejo or OpenBao and check saved credentials.
    #[command(
        after_long_help = "Examples:\n  collar auth login\n  collar auth status\n  collar auth bao login"
    )]
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Clone, inspect, or fork a repository.
    #[command(
        after_long_help = "Examples:\n  collar repo view -R ScottyLabs/collar\n  collar repo fork -R ScottyLabs/collar"
    )]
    Repo {
        #[command(subcommand)]
        command: RepoCommand,
    },
    /// Inspect and review pull requests.
    #[command(
        after_long_help = "Examples:\n  collar pr list\n  collar pr view 42\n  collar pr review 42 --approve"
    )]
    Pr {
        #[command(subcommand)]
        command: PrCommand,
    },
    /// Send a request to this forge's REST API.
    #[command(
        after_long_help = "Examples:\n  collar api user --method GET\n  collar api repos/ScottyLabs/collar/pulls\n\nEndpoints are relative to /api/v1 on the selected forge. GET is the default; fields imply POST unless --method is set. This command can write and requires the same authorization as the underlying operation."
    )]
    Api(ApiArgs),
    /// Discover declared ownership and service access without a clone.
    #[command(
        after_long_help = "Examples:\n  collar governance team list --json\n  collar governance project list\n  collar governance project view collar"
    )]
    Governance {
        #[command(subcommand)]
        command: GovernanceCommand,
    },
    /// Inspect nixbot builds, Kennel deployments, and previews
    #[command(after_long_help = "Examples:\n  collar kennel preview 42\n  collar kennel wait 42")]
    Kennel {
        #[command(subcommand)]
        command: KennelCommand,
    },
    /// Query service and deployment logs in Grafana through SSO
    #[command(
        after_long_help = "Examples:\n  collar logs labels unit\n  collar logs query '{unit=\"keycloak.service\"} |= \"LOGIN\"' --since 1440 --json"
    )]
    Logs {
        #[command(subcommand)]
        command: LogsCommand,
    },
}

pub fn run(cli: Cli) -> Result<()> {
    if let Command::Mcp(args) = &cli.command
        && args.worker
    {
        return crate::mcp::worker(&args.worker_args);
    }
    if let Command::Skill { command } = cli.command {
        return crate::skill::run(command);
    }

    let creating = matches!(
        &cli.command,
        Command::Config {
            command: config::Command::Set { .. }
        } | Command::Auth {
            command: AuthCommand::Login { .. }
        }
    );
    let mut config = Config::load(cli.config.clone(), cli.no_config, creating)?;
    config.read_cache.directory = cli.cache_dir.clone();
    config.read_cache.refresh = cli.refresh;
    let sources = Sources {
        config: &config,
        host: cli.host.as_deref(),
        cache: cli.cache_dir.as_deref(),
    };
    match cli.command {
        Command::Skill { command } => crate::skill::run(command),
        Command::Mcp(args) => crate::mcp::run(
            args,
            crate::mcp::Globals {
                host: cli.host.clone(),
                repo: cli.repo,
                config: cli.config,
                cache_dir: cli.cache_dir.clone(),
                no_config: cli.no_config,
                refresh: cli.refresh,
            },
        ),
        Command::Status(args) => {
            anyhow::ensure!(
                cli.repo.is_none(),
                "status spans repositories; use --owner instead of -R"
            );
            crate::status::run(
                args,
                &api(
                    crate::client::host_url(cli.host.as_deref().unwrap_or(config.host()))?,
                    &config,
                )?,
            )
        }
        Command::Docs { command } => crate::docs::run(command, &sources),
        Command::Completion { shell } => {
            shell.generate();
            Ok(())
        }
        Command::Issue { command } => {
            let repo = config.repo(cli.repo.as_deref(), cli.host.as_deref())?;
            crate::issues::run_issue(&api(repo.origin.clone(), &config)?, &repo, command)
        }
        Command::Label { command } => {
            let repo = config.repo(cli.repo.as_deref(), cli.host.as_deref())?;
            crate::issues::run_label(&api(repo.origin.clone(), &config)?, &repo, command)
        }
        Command::Release { command } => {
            let repo = config.repo(cli.repo.as_deref(), cli.host.as_deref())?;
            crate::releases::run(command, &api(repo.origin.clone(), &config)?, &repo)
        }
        Command::Actions { command } => {
            let repo = config.repo(cli.repo.as_deref(), cli.host.as_deref())?;
            crate::actions::run_run(command, &api(repo.origin.clone(), &config)?, &repo)
        }
        Command::Workflow { command } => {
            let repo = config.repo(cli.repo.as_deref(), cli.host.as_deref())?;
            crate::actions::run_workflow(command, &api(repo.origin.clone(), &config)?, &repo)
        }
        Command::Auth { command } => auth::run(command, &mut config, cli.host.as_deref()),
        Command::Changelog { command } => changelog::run(command, &sources),
        Command::Config { command } => config.run(command),
        Command::Secrets { command } => environment::secrets(command),
        Command::Dev { command } => environment::dev(command),
        Command::Check(args) => environment::checks(args),
        Command::Rfc(args) => rfc::run(args),
        Command::Doctor(args) => {
            doctor::run(args, &sources, cli.repo.as_deref(), cli.host.as_deref())
        }
        Command::Project { command } => projects::run_context(
            command,
            &sources,
            &config,
            cli.repo.as_deref(),
            cli.host.as_deref(),
        ),
        Command::Governance { command } => {
            projects::run_governance(command, &sources, cli.repo.as_deref(), cli.host.as_deref())
        }
        Command::Repo { command } => {
            repositories::run(command, &config, cli.repo.as_deref(), cli.host.as_deref())
        }
        Command::Api(args) => api::run(args, cli.host.as_deref(), &config),
        Command::Pr { command } => {
            let repo = config.repo(cli.repo.as_deref(), cli.host.as_deref())?;
            let api = api(repo.origin.clone(), &config)?;
            pull_requests::run(command, &api, &repo)
        }
        Command::Kennel { command } => {
            kennel::run(command, &config, cli.repo.as_deref(), cli.host.as_deref())
        }
        Command::Logs { command } => logs::run(command, &config, cli.host.as_deref()),
    }
}

#[cfg(test)]
mod command_docs;
