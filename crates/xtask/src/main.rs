use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use kubelint_schema::KubernetesVersion;
use xtask::e2e::{self, Outcome};
use xtask::schemas;

const USAGE: &str = "usage: cargo xtask gen-rule-docs | gen-corpus [--objects <N>] [<DIR>] \
                     | import-schemas <KUBERNETES_CHECKOUT> | e2e [<CODE>...]";
const CORPUS_OBJECTS: usize = 10_000;
const CORPUS_DIR: &str = "target/bench-corpus";
const OPENAPI_DIR: &str = "api/openapi-spec/v3";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result: Result<(), Box<dyn Error>> = match args.split_first() {
        Some((task, [])) if task == "gen-rule-docs" => gen_rule_docs().map_err(Into::into),
        Some((task, rest)) if task == "gen-corpus" => match corpus_args(rest) {
            Some((objects, dir)) => gen_corpus(objects, &dir).map_err(Into::into),
            None => return usage(),
        },
        Some((task, [checkout])) if task == "import-schemas" => import_schemas(Path::new(checkout)),
        Some((task, codes)) if task == "e2e" => run_e2e(codes),
        _ => return usage(),
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn gen_rule_docs() -> std::io::Result<()> {
    let root = xtask::repository_root();
    for path in xtask::orphan_rule_pages()? {
        std::fs::remove_file(root.join(path))?;
    }
    for (path, content) in xtask::rule_pages() {
        std::fs::write(root.join(path), content)?;
    }
    Ok(())
}

fn corpus_args(args: &[String]) -> Option<(usize, PathBuf)> {
    let mut objects = CORPUS_OBJECTS;
    let mut dir = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--objects" => objects = args.next()?.parse().ok()?,
            _ if dir.is_none() => dir = Some(PathBuf::from(arg)),
            _ => return None,
        }
    }
    Some((
        objects,
        dir.unwrap_or_else(|| xtask::repository_root().join(CORPUS_DIR)),
    ))
}

/// Replaces the `corpus-*.yaml` files of `dir` and leaves its other files alone.
fn gen_corpus(objects: usize, dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with("corpus-") && name.ends_with(".yaml") {
            std::fs::remove_file(&path)?;
        }
    }
    let files = xtask::corpus(objects);
    for (name, content) in &files {
        std::fs::write(dir.join(name), content)?;
    }
    println!(
        "wrote {objects} objects in {} files to {}",
        files.len(),
        dir.display()
    );
    Ok(())
}

/// Reads `api/openapi-spec/v3` of a Kubernetes checkout at a release tag and writes the
/// schema of that tag's minor version, replacing an earlier import of the same one.
fn import_schemas(checkout: &Path) -> Result<(), Box<dyn Error>> {
    let tag = git(checkout, &["describe", "--tags", "--exact-match", "HEAD"])?;
    let version = schemas::minor_version(&tag)
        .ok_or_else(|| format!("`{tag}` is not a release tag such as `v1.37.2`"))?
        .to_owned();
    let changes = git(checkout, &["status", "--porcelain", "--", OPENAPI_DIR])?;
    if !changes.is_empty() {
        return Err(format!("{OPENAPI_DIR} differs from {tag}:\n{changes}").into());
    }
    let commit = git(checkout, &["rev-parse", "HEAD"])?;
    let input = checkout.join(OPENAPI_DIR);
    let read = |path: &Path| {
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
    };
    let mut documents = Vec::new();
    for path in schemas::json_files(&input)
        .map_err(|error| format!("cannot read {}: {error}", input.display()))?
    {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        documents.push((name, read(&path)?));
    }
    let text = schemas::import(&documents)?;
    let output = xtask::repository_root().join(schemas::SCHEMAS_DIR);
    let sources_path = output.join("sources.toml");
    let mut sources = schemas::read_sources(&read(&sources_path)?)
        .map_err(|error| format!("{}: {error}", sources_path.display()))?;
    println!(
        "imported {tag} from {} files into {version}.json ({} bytes)",
        documents.len(),
        text.len()
    );
    std::fs::write(output.join(format!("{version}.json")), &text)?;
    sources.insert(version, schemas::Source { tag, commit });
    std::fs::write(&sources_path, schemas::write_sources(&sources))?;
    Ok(())
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`git {}` failed: {}", args.join(" "), stderr.trim()).into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

/// Sends every case of the checked rules (or of `codes`) to the API server that
/// `.github/scripts/e2e-apiserver.sh` started and fails when one disagrees with kubelint.
/// It labels namespaces, so it refuses any other `KUBECONFIG`.
fn run_e2e(codes: &[String]) -> Result<(), Box<dyn Error>> {
    let root = xtask::repository_root();
    let ours = root.join("target/e2e/state/kubeconfig").canonicalize().ok();
    let theirs =
        std::env::var_os("KUBECONFIG").and_then(|path| Path::new(&path).canonicalize().ok());
    if ours.is_none() || ours != theirs {
        return Err("KUBECONFIG must name the server of .github/scripts/e2e-apiserver.sh".into());
    }
    let version = server_version()?;
    let dir = root.join("target/e2e/cases");
    std::fs::create_dir_all(&dir)?;
    let selected: Vec<_> = e2e::CHECKS
        .iter()
        .filter(|rule| codes.is_empty() || codes.iter().any(|code| code == rule.code))
        .collect();
    if let Some(code) = codes
        .iter()
        .find(|code| !selected.iter().any(|rule| rule.code == *code))
    {
        return Err(format!("{code} has no end to end check").into());
    }
    let mut checked = Vec::new();
    for check in selected {
        let rule = e2e::rule(check.code).ok_or_else(|| format!("no rule {}", check.code))?;
        let path = e2e::fixture_path(rule);
        let cases = e2e::cases(rule, &std::fs::read(root.join(&path))?, version)
            .map_err(|error| format!("{path}: {error}"))?;
        checked.push((check, path, cases));
    }
    define(&e2e::definitions(
        checked.iter().flat_map(|(.., cases)| cases),
    )?)?;
    let mut mismatches = 0;
    for (check, path, cases) in &checked {
        let mut files = Vec::new();
        for case in cases {
            let place = format!("{path}:{}", case.line);
            if let Some(reason) = &case.skip {
                println!("skip     {place}: {reason}");
                continue;
            }
            let file = dir.join(format!("{}-{}.yaml", check.code, case.line));
            std::fs::write(&file, &case.bytes)?;
            files.push((case, place, file.to_string_lossy().into_owned()));
        }
        let stored: Vec<&str> = files.iter().map(|(.., file)| file.as_str()).collect();
        let store = check.request == e2e::Request::Store;
        if store {
            delete(&stored)?;
        }
        create_namespaces(check, cases)?;
        for (case, place, file) in &files {
            let mut args = check.request.args().to_vec();
            args.extend(["-f", file]);
            let outcome = kubectl(&args, None)?;
            mismatches += report(place, e2e::mismatch(check, case, &outcome), &outcome);
            if let Some(fixed) = &case.fixed {
                let path = dir.join(format!("{}-{}-fixed.yaml", check.code, case.line));
                let (verdict, outcome) = send_fixed(check, fixed, &path)?;
                mismatches += report(&format!("{place} (fixed)"), verdict, &outcome);
            }
        }
        if store {
            delete(&stored)?;
        }
    }
    if mismatches > 0 {
        return Err(format!(
            "{mismatches} case(s) disagree with the Kubernetes {version} API server"
        )
        .into());
    }
    Ok(())
}

/// Creates `default` and every namespace that a case without a skip marker uses, labeled
/// for a Pod Security check.
fn create_namespaces(check: &e2e::Check, cases: &[e2e::Case]) -> Result<(), Box<dyn Error>> {
    let mut namespaces = vec!["default"];
    namespaces.extend(
        cases
            .iter()
            .filter(|case| case.skip.is_none())
            .flat_map(|case| case.namespaces.iter().map(String::as_str)),
    );
    namespaces.sort_unstable();
    namespaces.dedup();
    for namespace in namespaces {
        let manifest = serde_json::json!({
            "apiVersion": "v1",
            "kind": "Namespace",
            "metadata": {
                "name": namespace,
                "labels": match check.stage {
                    e2e::Stage::PodSecurity(level) => serde_json::json!({
                        "pod-security.kubernetes.io/enforce": level.as_str(),
                    }),
                    _ => serde_json::json!({}),
                },
            },
        });
        let outcome = kubectl(&["apply", "-f", "-"], Some(&manifest.to_string()))?;
        if outcome.output.contains(" is invalid:") {
            println!("no namespace {namespace}: the server rejects the name");
        } else if !outcome.accepted {
            return Err(format!("cannot create namespace {namespace}: {}", outcome.output).into());
        }
    }
    Ok(())
}

/// Creates `definitions` and waits until the server serves their kinds. A definition of
/// the same name that an earlier run left is deleted first, since the server refuses an
/// update that drops a version it stores.
fn define(definitions: &[serde_json::Value]) -> Result<(), Box<dyn Error>> {
    if definitions.is_empty() {
        return Ok(());
    }
    let list =
        serde_json::json!({"apiVersion": "v1", "kind": "List", "items": definitions}).to_string();
    for args in [
        &["delete", "--ignore-not-found", "-f", "-"][..],
        &["create", "-f", "-"],
        &[
            "wait",
            "--for=condition=Established",
            "--timeout=60s",
            "-f",
            "-",
        ],
    ] {
        let outcome = kubectl(args, Some(&list))?;
        if !outcome.accepted {
            return Err(format!("cannot define the custom resources: {}", outcome.output).into());
        }
    }
    Ok(())
}

/// Prints the verdict on one case and returns 1 for a mismatch.
fn report(place: &str, verdict: Option<String>, outcome: &Outcome) -> usize {
    let Some(reason) = verdict else {
        println!("ok       {place}");
        return 0;
    };
    println!("mismatch {place}: {reason}\n{}", outcome.output.trim_end());
    1
}

/// Sends a fixed case, or explains why its fixes failed.
fn send_fixed(
    check: &e2e::Check,
    fixed: &Result<String, String>,
    path: &Path,
) -> Result<(Option<String>, Outcome), Box<dyn Error>> {
    let text = match fixed {
        Ok(text) => text,
        Err(error) => {
            let outcome = Outcome {
                accepted: false,
                output: String::new(),
            };
            return Ok((Some(format!("the fix failed: {error}")), outcome));
        }
    };
    std::fs::write(path, text)?;
    let path = path.to_string_lossy();
    let mut args = check.request.for_fixed().args().to_vec();
    args.extend(["-f", &path]);
    let outcome = kubectl(&args, None)?;
    Ok((e2e::fixed_mismatch(check, &outcome), outcome))
}

/// Deletes the objects of `files`, last file first. An object made from a `generateName`
/// stays: it cannot be named in a file, and it gets a new name each time, so a later run
/// never collides with it. Deleting a namespace never finishes without the namespace
/// controller, so this finishes it the way that controller would.
fn delete(files: &[&str]) -> Result<(), Box<dyn Error>> {
    for file in files.iter().rev() {
        let outcome = kubectl(
            &["delete", "--ignore-not-found", "--wait=false", "-f", file],
            None,
        )?;
        if !outcome.accepted && !outcome.output.contains("resource name may not be empty") {
            return Err(format!("cannot delete {file}: {}", outcome.output).into());
        }
    }
    let outcome = kubectl(&["get", "namespaces", "--output=json"], None)?;
    let list: serde_json::Value = serde_json::from_str(&outcome.output)
        .map_err(|_| format!("cannot list namespaces: {}", outcome.output.trim()))?;
    let terminating = list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|namespace| !namespace["metadata"]["deletionTimestamp"].is_null())
        .filter_map(|namespace| namespace["metadata"]["name"].as_str());
    for name in terminating {
        let finalized = serde_json::json!({
            "apiVersion": "v1",
            "kind": "Namespace",
            "metadata": {"name": name},
            "spec": {"finalizers": []},
        });
        let path = format!("/api/v1/namespaces/{name}/finalize");
        let outcome = kubectl(
            &["replace", "--raw", &path, "-f", "-"],
            Some(&finalized.to_string()),
        )?;
        if !outcome.accepted {
            return Err(format!("cannot delete namespace {name}: {}", outcome.output).into());
        }
    }
    Ok(())
}

fn server_version() -> Result<KubernetesVersion, Box<dyn Error>> {
    let outcome = kubectl(&["get", "--raw", "/version"], None)?;
    let reply: serde_json::Value = serde_json::from_str(&outcome.output)
        .map_err(|_| format!("no API server answered: {}", outcome.output.trim()))?;
    let git_version = reply["gitVersion"].as_str().unwrap_or_default();
    KubernetesVersion::parse(git_version).ok_or_else(|| {
        format!("kubelint has no schema for the server's version {git_version}").into()
    })
}

fn kubectl(args: &[&str], input: Option<&str>) -> Result<Outcome, Box<dyn Error>> {
    let mut child = Command::new("kubectl")
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run kubectl: {error}"))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        std::io::Write::write_all(&mut stdin, input.as_bytes())?;
    }
    let output = child.wait_with_output()?;
    Ok(Outcome {
        accepted: output.status.success(),
        output: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    })
}
