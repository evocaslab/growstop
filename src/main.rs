//! The `growstop` command.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use growstop::rules::{self, Report};
use serde::Serialize;

/// Refuse new logic in scripts that should be split or ported.
///
/// Exit code 0: nothing refused. 1: something is. 2: the check could not be done.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check a change against the branch it lands on
    Check {
        /// The branch or commit the change lands on
        #[arg(long, default_value = "origin/main")]
        base: String,
        /// The checkout
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// Print one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Print the contract for AI agents and scripts: commands, exit codes, the JSON
    AgentHelp,
}

/// The version of the `--json` output. A removed, renamed or retyped key raises it.
const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
struct Output<'a> {
    schema_version: u32,
    #[serde(flatten)]
    report: &'a Report,
}

fn main() -> ExitCode {
    let (base, root, json) = match Cli::parse().command {
        Command::Check { base, root, json } => (base, root, json),
        Command::AgentHelp => {
            print!(
                "{}",
                include_str!("../skills/growstop/references/agent-help.txt")
            );
            return ExitCode::SUCCESS;
        }
    };
    let today = jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date();
    let shown = rules::check(&root, &base, today).and_then(|report| {
        let text = if json {
            let output = Output {
                schema_version: SCHEMA_VERSION,
                report: &report,
            };
            serde_json::to_string_pretty(&output)
                .map_err(|e| growstop::Error::new(e.to_string()))?
        } else {
            text(&report)
        };
        Ok((text, report.findings.is_empty()))
    });
    match shown {
        Ok((text, clean)) => {
            println!("{text}");
            ExitCode::from(u8::from(!clean))
        }
        Err(error) => {
            eprintln!("growstop: not checked: {error}");
            ExitCode::from(2)
        }
    }
}

fn text(report: &Report) -> String {
    let mut out: Vec<String> = report
        .notes
        .iter()
        .map(|note| format!("note: {note}"))
        .collect();
    out.extend(
        report
            .excepted
            .iter()
            .map(|item| format!("excepted: {}: {}", item.path, item.reason)),
    );
    out.extend(
        report
            .findings
            .iter()
            .map(|finding| format!("refused: {}: {}", finding.path, finding.why)),
    );
    out.push(if report.findings.is_empty() {
        "growstop: nothing refused".to_owned()
    } else {
        format!(
            "growstop: {} refused; {}",
            report.findings.len(),
            report.advice
        )
    });
    out.join("\n")
}
