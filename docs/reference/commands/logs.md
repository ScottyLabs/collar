# `collar logs`

Global options apply to every command below; see the [command index](index.md).

```text
Query service and deployment logs in Grafana through SSO

Usage: collar logs <COMMAND>

Commands:
  query   Run a LogQL query and print matching lines, oldest first
  labels  List log label names, or the values of one label
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help
          Print help (see a summary with '-h')

Examples:
  collar logs labels unit
  collar logs query '{unit="keycloak.service"} |= "LOGIN"' --since 1440 --json
```

## `collar logs query`

```text
Run a LogQL query and print matching lines, oldest first

Usage: collar logs query [OPTIONS] <QUERY>

Arguments:
  <QUERY>
          LogQL query, for example {unit="keycloak.service"} |= "error"

Options:
      --since <SINCE>
          Minutes of logs to query, up to the 30-day retention

          [default: 60]

      --tail <TAIL>
          Maximum log lines

          [default: 100]

      --direction <DIRECTION>
          Keep the newest (backward) or oldest (forward) lines when the limit is reached

          [default: backward]
          [possible values: backward, forward]

      --json [<FIELDS>]
          Output selected JSON fields (comma-separated); omit fields for all

  -h, --help
          Print help (see a summary with '-h')

Examples:
  collar logs query '{unit="keycloak.service"} |= "LOGIN"' --since 1440
  collar logs query '{project="terrier"} |~ "(?i)error"' --tail 200 --json

The query runs against Loki with your saved university SSO session and Grafana permissions. Use collar logs labels to discover stream labels. Logs can contain personal or sensitive data.
```

## `collar logs labels`

```text
List log label names, or the values of one label

Usage: collar logs labels [OPTIONS] [NAME]

Arguments:
  [NAME]
          Label whose values to list, such as unit or project

Options:
      --since <SINCE>
          Minutes of logs to inspect, up to the 30-day retention

          [default: 1440]

      --json [<FIELDS>]
          Output selected JSON fields (comma-separated); omit fields for all

  -h, --help
          Print help (see a summary with '-h')

Examples:
  collar logs labels
  collar logs labels unit --since 4320
  collar logs labels project --json
```
