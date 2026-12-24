use anyhow::Result;
use clap::Subcommand;

use crate::{client::host_url, config::Config, output::Output, sso::logs, ui};

#[derive(Subcommand)]
pub(super) enum LogsCommand {
    /// Run a LogQL query and print matching lines, oldest first
    #[command(
        after_long_help = "Examples:\n  collar logs query '{unit=\"keycloak.service\"} |= \"LOGIN\"' --since 1440\n  collar logs query '{project=\"terrier\"} |~ \"(?i)error\"' --tail 200 --json\n\nThe query runs against Loki with your saved university SSO session and Grafana permissions. Use collar logs labels to discover stream labels. Logs can contain personal or sensitive data."
    )]
    Query {
        /// LogQL query, for example {unit="keycloak.service"} |= "error".
        query: String,
        /// Minutes of logs to query, up to the 30-day retention.
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=43200))]
        since: u64,
        /// Maximum log lines.
        #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u64).range(1..=1000))]
        tail: u64,
        /// Keep the newest (backward) or oldest (forward) lines when the limit is reached.
        #[arg(long, value_enum, default_value_t = logs::Direction::Backward)]
        direction: logs::Direction,
        #[command(flatten)]
        output: Output,
    },
    /// List log label names, or the values of one label
    #[command(
        after_long_help = "Examples:\n  collar logs labels\n  collar logs labels unit --since 4320\n  collar logs labels project --json"
    )]
    Labels {
        /// Label whose values to list, such as unit or project.
        name: Option<String>,
        /// Minutes of logs to inspect, up to the 30-day retention.
        #[arg(long, default_value_t = 1440, value_parser = clap::value_parser!(u64).range(1..=43200))]
        since: u64,
        #[command(flatten)]
        output: Output,
    },
}

pub(super) fn run(command: LogsCommand, config: &Config, host: Option<&str>) -> Result<()> {
    let origin = host_url(host.unwrap_or(config.host()))?;
    match command {
        LogsCommand::Query {
            query,
            since,
            tail,
            direction,
            output,
        } => {
            output.validate_fields(&["timestamp", "line", "labels"])?;
            let (endpoints, session) = crate::auth::grafana_session(&origin, config)?;
            let entries = logs::query_range(&endpoints, &session, &query, tail, since, direction)?;
            output.print(&entries, || {
                for entry in &entries {
                    ui::detail(&entry.timestamp, &entry.line);
                }
            })
        }
        LogsCommand::Labels {
            name,
            since,
            output,
        } => {
            output.validate_fields(&[])?;
            let (endpoints, session) = crate::auth::grafana_session(&origin, config)?;
            let values = logs::labels(&endpoints, &session, name.as_deref(), since)?;
            output.print(&values, || {
                for value in &values {
                    println!("{value}");
                }
            })
        }
    }
}
