//! The `kubelint` command-line interface: parses arguments, discovers files, calls the
//! linter, renders output and picks the exit code. Logic belongs in the library crates.

mod discover;
mod fixing;
mod rules_cmd;
mod self_cmd;

use std::io::{IsTerminal as _, Read as _};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use anyhow::Context as _;
use clap::{Parser, Subcommand, ValueEnum};
use kubelint_diagnostics::{Applicability, Severity};
use kubelint_linter::{Linter, rules};
use kubelint_output::{
    GithubRenderer, HumanRenderer, JsonRenderer, SarifRenderer, SarifRule, Summary,
};
use kubelint_settings::{ConfigSource, Overrides, SettingsError};
use kubelint_source::SourceFile;

use crate::discover::{Discovery, Input, SkippedChart};

/// A fast, friendly linter for Kubernetes manifests.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Lint Kubernetes manifests.
    Check(CheckArgs),
    /// List every rule with its code, name, category and defaults.
    Rules {
        /// The output format.
        #[arg(long, value_enum, default_value_t = rules_cmd::RulesFormat::Text)]
        format: rules_cmd::RulesFormat,
    },
    /// Explain one rule: what it catches, why it matters and how to fix it.
    Rule {
        /// The rule's code (`KL1001`) or name (`missing-api-version`).
        rule: String,
    },
    /// Run the language server, which speaks the Language Server Protocol over standard
    /// input and output, for editors.
    Server,
    /// Manage this kubelint installation.
    #[command(name = "self", subcommand)]
    SelfCmd(self_cmd::SelfCommand),
}

#[derive(Debug, clap::Args)]
struct CheckArgs {
    /// Files or directories to lint, or `-` for standard input. Directories are searched
    /// for `*.yaml` and `*.yml` files, honoring `.gitignore`, `.ignore` and the global git
    /// excludes. When a directory has no such file left and the `.gitignore` and `.ignore`
    /// files above it (or the repository's `.git/info/exclude`) hide all of its YAML files,
    /// it is searched again without them.
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,

    /// The output format.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    format: OutputFormat,

    /// When to color the human output.
    #[arg(long, value_enum, default_value_t = ColorChoice::Auto)]
    color: ColorChoice,

    /// Use this configuration file instead of looking for `kubelint.toml` or
    /// `.kubelint.toml` in the current directory and its parents.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Ignore every configuration file.
    #[arg(long, conflicts_with = "config")]
    isolated: bool,

    /// Rules to run, replacing the configuration's `select`: rule codes, code prefixes
    /// (`KL2`), categories (`security`) or rule names, separated by commas.
    #[arg(long, value_name = "RULES", value_delimiter = ',')]
    select: Option<Vec<String>>,

    /// Rules not to run, replacing the configuration's `ignore`. Same selectors as
    /// `--select`.
    #[arg(long, value_name = "RULES", value_delimiter = ',')]
    ignore: Option<Vec<String>>,

    /// The lowest severity that makes the run fail (exit code 1), replacing the
    /// configuration's `fail-on`. Defaults to `warning`.
    #[arg(long, value_enum, value_name = "SEVERITY")]
    fail_on: Option<FailOn>,

    /// The Kubernetes version to check against (`1.37` or `v1.37`; a patch number is
    /// ignored), replacing the configuration's `kubernetes-version`. Defaults to the
    /// latest supported version.
    #[arg(long, value_name = "VERSION")]
    kubernetes_version: Option<String>,

    #[command(flatten)]
    fixing: FixArgs,
}

#[derive(Debug, clap::Args)]
struct FixArgs {
    /// Apply the safe fixes of the findings and write the files that change, then report
    /// the findings left. With `-`, the fixed text goes to stdout and the findings to
    /// stderr.
    #[arg(long, group = "fixing")]
    fix: bool,

    /// Print a unified diff of the fixes `--fix` would apply and change nothing. Exits 1
    /// when some file would change.
    #[arg(long, group = "fixing", conflicts_with_all = ["format", "fail_on"])]
    diff: bool,

    /// With `--fix` or `--diff`, also apply unsafe fixes, which may change what the
    /// manifest means.
    #[arg(long, requires = "fixing")]
    unsafe_fixes: bool,
}

impl FixArgs {
    fn applicability(&self) -> Applicability {
        if self.unsafe_fixes {
            Applicability::Unsafe
        } else {
            Applicability::Safe
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FailOn {
    /// Fail on errors only.
    Error,
    /// Fail on warnings and errors.
    Warning,
    /// Fail on any finding.
    Info,
}

impl From<FailOn> for Severity {
    fn from(level: FailOn) -> Self {
        match level {
            FailOn::Error => Self::Error,
            FailOn::Warning => Self::Warning,
            FailOn::Info => Self::Info,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum OutputFormat {
    /// Code snippets with explanations, for people.
    Human,
    /// One JSON document, for scripts (see `docs/user/output-formats.md`).
    Json,
    /// SARIF 2.1.0, for GitHub code scanning and other dashboards.
    Sarif,
    /// GitHub Actions workflow commands, shown as annotations on the changed lines.
    Github,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ColorChoice {
    /// Color when writing to a terminal and `NO_COLOR` is not set.
    Auto,
    /// Always color.
    Always,
    /// Never color.
    Never,
}

const EXIT_FINDINGS: u8 = 1;
const EXIT_FAILURE: u8 = 2;

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            // `--help` and `--version` are not failures.
            let code = if err.use_stderr() { EXIT_FAILURE } else { 0 };
            let _ = err.print();
            return ExitCode::from(code);
        }
    };
    let result = match cli.command {
        Command::Check(args) => check(args),
        Command::Rules { format } => print(&rules_cmd::list(format), ExitCode::SUCCESS),
        Command::Rule { rule } => match rules_cmd::explain(&rule) {
            Some(text) => print(&text, ExitCode::SUCCESS),
            None => Err(match kubelint_linter::suggest_rule(&rule) {
                Some(suggestion) => anyhow::anyhow!(
                    "unknown rule `{rule}`: did you mean `{suggestion}`? Run `kubelint rules` \
                     to list the rule codes and names"
                ),
                None => anyhow::anyhow!(
                    "unknown rule `{rule}`: run `kubelint rules` to list the rule codes and names"
                ),
            }),
        },
        Command::Server => server(),
        Command::SelfCmd(command) => self_cmd::run(&command),
    };
    match result {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

/// Prints an invalid configuration or selector and returns exit code 2. An unreadable
/// file is returned as an error.
fn settings_error(err: SettingsError, color: bool) -> anyhow::Result<ExitCode> {
    let SettingsError::Invalid {
        message,
        file,
        range,
    } = err
    else {
        return Err(err.into());
    };
    match file {
        Some(file) => eprint!(
            "{}",
            HumanRenderer::new(color).render_error(&file, &message, range)
        ),
        None => eprintln!("error: {message}"),
    }
    Ok(ExitCode::from(EXIT_FAILURE))
}

fn check(args: CheckArgs) -> anyhow::Result<ExitCode> {
    let start = Instant::now();
    let filter = args.fixing.fix && args.paths.iter().any(|path| path.as_os_str() == "-");
    let report_on_terminal = if filter {
        std::io::stderr().is_terminal()
    } else {
        std::io::stdout().is_terminal()
    };
    let color = match args.color {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => report_on_terminal && std::env::var_os("NO_COLOR").is_none(),
    };
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let source = if args.isolated {
        ConfigSource::None
    } else if let Some(path) = args.config {
        ConfigSource::File(path)
    } else {
        ConfigSource::Discover
    };
    let overrides = Overrides {
        select: args.select,
        ignore: args.ignore,
        fail_on: args.fail_on.map(Severity::from),
        kubernetes_version: args.kubernetes_version,
    };
    let settings = match kubelint_settings::load(source, &overrides, &cwd) {
        Ok(settings) => settings,
        Err(err) => return settings_error(err, color),
    };
    let discovery = discover::inputs(&args.paths, settings.exclude.as_ref())?;
    if let Some(note) = helm_note(&discovery) {
        eprintln!("{note}");
    }
    let mut files = read_inputs(&discovery.inputs)?;
    let linter = Linter::new(settings.rules).with_kubernetes_version(settings.kubernetes_version);
    let result = linter.lint(&files);
    let FixArgs { fix, diff, .. } = args.fixing;
    let outcome = if fix || diff {
        fixing::fix(
            &linter,
            &discovery.inputs,
            &mut files,
            result.diagnostics,
            args.fixing.applicability(),
            if diff {
                fixing::Mode::Preview
            } else {
                fixing::Mode::Write
            },
        )
    } else {
        fixing::Outcome {
            diagnostics: result.diagnostics,
            ..fixing::Outcome::default()
        }
    };
    if diff {
        return print_diff(&outcome, &files);
    }
    let summary = Summary {
        files_checked: files.len(),
        objects_checked: result.objects_checked,
        files_skipped: discovery.files_skipped(),
        findings_fixed: outcome.fixed,
        elapsed: Some(start.elapsed()),
    };
    let diagnostics = &outcome.diagnostics;
    let output = match args.format {
        OutputFormat::Human => {
            HumanRenderer::new(color).render(&files, diagnostics, rule_name, &summary)
        }
        OutputFormat::Json => JsonRenderer.render(&files, diagnostics, rule_name, &summary),
        OutputFormat::Github => GithubRenderer.render(&files, diagnostics, rule_name, &summary),
        OutputFormat::Sarif => SarifRenderer::new(env!("CARGO_PKG_VERSION"), &sarif_rules())
            .render(&files, diagnostics),
    };
    let code = ExitCode::from(if outcome.failed {
        EXIT_FAILURE
    } else if kubelint_linter::fails(diagnostics, settings.fail_on) {
        EXIT_FINDINGS
    } else {
        0
    });
    let stdin = discovery
        .inputs
        .iter()
        .position(|input| matches!(input, Input::Stdin));
    match stdin {
        Some(i) if filter => {
            print(files[i].text(), code)?;
            write_to(std::io::stderr().lock(), &output, code)
        }
        _ => print(&output, code),
    }
}

fn server() -> anyhow::Result<ExitCode> {
    let (connection, io_threads) = lsp_server::Connection::stdio();
    kubelint_lsp::run(&connection)?;
    drop(connection);
    io_threads.join()?;
    Ok(ExitCode::SUCCESS)
}

/// `--diff`: the diff of every changed file on stdout, a count on stderr, exit code 1
/// when some file would change.
fn print_diff(outcome: &fixing::Outcome, files: &[SourceFile]) -> anyhow::Result<ExitCode> {
    let diff: String = outcome
        .originals
        .iter()
        .map(|(i, original)| {
            let path = original.path().to_string_lossy().replace('\\', "/");
            fixing::unified_diff(&path, original.text(), files[*i].text())
        })
        .collect();
    let code = if outcome.failed {
        EXIT_FAILURE
    } else if outcome.originals.is_empty() {
        0
    } else {
        EXIT_FINDINGS
    };
    print(&diff, ExitCode::from(code))?;
    if outcome.originals.is_empty() {
        eprintln!("Nothing to fix.");
    } else {
        eprintln!(
            "Would fix {} in {}.",
            plural(outcome.fixed, "finding"),
            plural(outcome.originals.len(), "file")
        );
    }
    Ok(ExitCode::from(code))
}

/// `1 file`, `2 files`.
fn plural(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("{n} {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

fn print(text: &str, code: ExitCode) -> anyhow::Result<ExitCode> {
    write_to(std::io::stdout().lock(), text, code)
}

fn write_to(mut out: impl std::io::Write, text: &str, code: ExitCode) -> anyhow::Result<ExitCode> {
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .context("cannot write the output")?;
    Ok(code)
}

fn sarif_rules() -> Vec<SarifRule<'static>> {
    rules::ALL
        .iter()
        .map(|rule| {
            let meta = rule.meta();
            SarifRule {
                code: meta.code,
                name: meta.name,
                summary: meta.summary,
                explanation: meta.explanation,
                category: meta.category.as_str(),
                default_severity: meta.default_severity,
            }
        })
        .collect()
}

/// A file that cannot be read stops the run with exit code 2.
fn read_inputs(inputs: &[Input]) -> anyhow::Result<Vec<SourceFile>> {
    inputs
        .iter()
        .map(|input| match input {
            Input::Stdin => {
                let mut text = String::new();
                std::io::stdin()
                    .read_to_string(&mut text)
                    .context("cannot read standard input")?;
                Ok(SourceFile::new("<stdin>", text))
            }
            Input::File(path) => {
                let text = std::fs::read_to_string(path)
                    .with_context(|| format!("cannot read {}", path.display()))?;
                Ok(SourceFile::new(path.clone(), text))
            }
        })
        .collect()
}

/// One note for all skipped Helm charts, telling the user how to lint them anyway.
fn helm_note(discovery: &Discovery) -> Option<String> {
    let files = plural(discovery.files_skipped(), "file");
    let dir = |chart: &SkippedChart| chart.dir.to_string_lossy().replace('\\', "/");
    let (what, chart) = match discovery.skipped_charts.as_slice() {
        [] => return None,
        [one] => (format!("the Helm chart `{}`", dir(one)), dir(one)),
        many => {
            let dirs: Vec<String> = many.iter().map(|c| format!("`{}`", dir(c))).collect();
            let what = format!("{} Helm charts ({})", many.len(), dirs.join(", "));
            (what, "<chart>".to_owned())
        }
    };
    Some(format!(
        "note: skipped {files} of {what}; kubelint checks rendered manifests, not templates\n  \
         = help: run `helm template {chart} | kubelint check -`"
    ))
}

fn rule_name(code: &str) -> Option<&'static str> {
    rules::ALL
        .iter()
        .map(|rule| rule.meta())
        .find(|meta| meta.code == code)
        .map(|meta| meta.name)
}
