use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{Endpoints, Session, client, now, read_json};

#[derive(Serialize, Deserialize)]
pub struct Line {
    pub timestamp: String,
    pub line: String,
}

#[derive(Serialize)]
pub struct Entry {
    pub timestamp: String,
    pub line: String,
    pub labels: BTreeMap<String, String>,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Direction {
    Backward,
    Forward,
}

impl Direction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Backward => "backward",
            Self::Forward => "forward",
        }
    }
}

const MAX_QUERY_BYTES: usize = 16 * 1024;

/// Reads the newest lines Kennel logged for one deployment.
pub fn read(
    endpoints: &Endpoints,
    session: &Session,
    project: &str,
    branch: &str,
    commit: &str,
    limit: u64,
    minutes: u64,
) -> Result<Vec<Line>> {
    ensure!(
        [40, 64].contains(&commit.len()) && commit.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "deployment log query requires a full commit hash"
    );
    let query = format!(
        "{{project={}}} | branch={} | commit={}",
        serde_json::to_string(project)?,
        serde_json::to_string(branch)?,
        serde_json::to_string(commit)?
    );
    Ok(query_range(
        endpoints,
        session,
        &query,
        limit,
        minutes,
        Direction::Backward,
    )?
    .into_iter()
    .map(|entry| Line {
        timestamp: entry.timestamp,
        line: entry.line,
    })
    .collect())
}

/// Runs a LogQL query over the last `minutes` and returns at most `limit` lines, oldest first.
pub fn query_range(
    endpoints: &Endpoints,
    session: &Session,
    query: &str,
    limit: u64,
    minutes: u64,
    direction: Direction,
) -> Result<Vec<Entry>> {
    ensure!(
        (1..=1000).contains(&limit),
        "log query exceeds allowed bounds"
    );
    ensure!(
        !query.trim().is_empty() && query.len() <= MAX_QUERY_BYTES,
        "LogQL query must be 1 to {MAX_QUERY_BYTES} bytes"
    );
    let (start, end) = range(minutes)?;
    #[derive(Deserialize)]
    struct Response {
        status: String,
        data: Data,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        result_type: String,
        result: Vec<Stream>,
    }
    #[derive(Deserialize)]
    struct Stream {
        #[serde(default)]
        stream: BTreeMap<String, String>,
        values: Vec<Vec<serde_json::Value>>,
    }
    let response: Response = get(
        endpoints,
        session,
        "query_range",
        &[
            ("query", query.into()),
            ("start", format!("{start}000000000")),
            ("end", format!("{end}000000000")),
            ("limit", limit.to_string()),
            ("direction", direction.as_str().into()),
        ],
    )?;
    ensure!(
        response.status == "success" && response.data.result_type == "streams",
        "Grafana returned an invalid log response"
    );
    let mut entries = Vec::new();
    for stream in response.data.result {
        for value in stream.values {
            ensure!(
                entries.len() < limit as usize,
                "Grafana exceeded the log line limit"
            );
            ensure!(value.len() == 2 || value.len() == 3, "invalid log entry");
            let timestamp = value[0].as_str().context("invalid log timestamp")?;
            let timestamp_value: u128 = timestamp.parse().context("invalid log timestamp")?;
            ensure!(
                timestamp_value >= u128::from(start) * 1_000_000_000
                    && timestamp_value <= u128::from(end) * 1_000_000_000,
                "Grafana returned logs outside the requested range"
            );
            entries.push(Entry {
                timestamp: timestamp.into(),
                line: value[1].as_str().context("invalid log line")?.to_owned(),
                labels: stream.stream.clone(),
            });
        }
    }
    entries.sort_by(|left, right| {
        left.timestamp
            .len()
            .cmp(&right.timestamp.len())
            .then_with(|| left.timestamp.cmp(&right.timestamp))
    });
    Ok(entries)
}

/// Lists label names, or the values of label `name`, seen in the last `minutes`.
pub fn labels(
    endpoints: &Endpoints,
    session: &Session,
    name: Option<&str>,
    minutes: u64,
) -> Result<Vec<String>> {
    // The name becomes a path segment, so only Loki's label name syntax is accepted.
    let path = match name {
        Some(name) => {
            ensure!(
                name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
                    && name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
                "invalid log label name: {name}"
            );
            format!("label/{name}/values")
        }
        None => "labels".into(),
    };
    let (start, end) = range(minutes)?;
    #[derive(Deserialize)]
    struct Response {
        status: String,
        #[serde(default)]
        data: Vec<String>,
    }
    let response: Response = get(
        endpoints,
        session,
        &path,
        &[
            ("start", format!("{start}000000000")),
            ("end", format!("{end}000000000")),
        ],
    )?;
    ensure!(
        response.status == "success",
        "Grafana returned an invalid label response"
    );
    let mut values = response.data;
    values.sort();
    values.dedup();
    Ok(values)
}

fn range(minutes: u64) -> Result<(u64, u64)> {
    ensure!(
        (1..=43200).contains(&minutes),
        "log query exceeds allowed bounds"
    );
    let end = now()?;
    let start = end
        .checked_sub(minutes * 60)
        .context("invalid log time range")?;
    Ok((start, end))
}

fn get<T: DeserializeOwned>(
    endpoints: &Endpoints,
    session: &Session,
    path: &str,
    parameters: &[(&str, String)],
) -> Result<T> {
    ensure!(
        endpoints.matches(session),
        "saved SSO session belongs to different endpoints"
    );
    let mut url = endpoints
        .grafana
        .join("api/datasources/proxy/uid/loki/loki/api/v1/")?
        .join(path)?;
    url.query_pairs_mut().extend_pairs(parameters);
    let response = client()?
        .get(url)
        .header("X-JWT-Assertion", &session.access_token)
        .send()
        .map_err(|_| anyhow::anyhow!("Grafana log query unavailable"))?;
    ensure!(
        response.status().is_success(),
        "Grafana rejected the log query (HTTP {})",
        response.status().as_u16()
    );
    read_json(response)
}
