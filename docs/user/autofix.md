# Autofix

Some rules can fix what they find. `kubelint check --fix` applies those fixes, writes
the files that change, and then reports the findings that are left.

```console
$ kubelint check --fix k8s/
error[KL1102]: `data[nested]` of ConfigMap `plain` must be a string, not a mapping
 --> k8s/config.yaml:7:11
...
Found 1 error after fixing 2 findings. Checked 2 files and 3 objects in 9ms.
```

`kubelint rules` shows which rules offer fixes, in its `FIX` column, and
`kubelint rule <CODE>` says it on the rule's page.

## Safe and unsafe fixes

- A **safe** fix keeps the manifest's meaning: the object the API server receives is
  the one the file already spells out. Quoting `value: 8080` as `value: "8080"` (KL1009)
  is safe, because a Kubernetes env value is a string and the characters stay the same.
- An **unsafe** fix may change what the manifest means: it picks one reading among
  several, adds a field or changes what a container may do.

`--fix` applies safe fixes only. `--fix --unsafe-fixes` applies both, so read the
changes before you commit them. `--unsafe-fixes` without `--fix` is an error.

## What gets fixed

- Only findings that would be reported. Findings silenced by a
  [suppression](suppressions.md) and findings of rules that are not selected are never
  fixed.
- Findings below `fail-on` are fixed too: the threshold decides the exit code, not what
  is worth fixing.
- A finding on a YAML alias (`*name`) or a merge key (`<<: *name`) is not fixed, because
  the edit would change the anchor and every other place that uses it.
- A fix edits only the text of its finding, so comments and formatting stay as they
  are. A file is written only when its text changes, and keeps its permissions.

Fixing a file runs in passes: kubelint applies every fix that does not overlap another,
lints the new text again, and repeats until nothing is left to fix.

## Output and exit code

After fixing, kubelint reports the findings left, in the format you chose, with
positions in the fixed text. The exit code follows those findings and `fail-on`, as for
a plain `kubelint check`: `0` when nothing at or above `fail-on` is left, `1` otherwise.
Human and GitHub output add how many findings were fixed to the summary line. JSON and
SARIF output list only the findings left, so their schemas do not change.

If the fixes of a file fail to settle after ten passes or break its YAML, that is a bug
in kubelint. The file is left unchanged and its findings are reported from its original
text, an error naming the file goes to stderr, the other files are still fixed, and the
run exits with code `2`. A fixed file that cannot be written (it is read-only, for
example) is treated the same way.

## Standard input

With `-`, `--fix` works as a filter: the fixed text goes to stdout and the findings to
stderr, in the format you chose (so JSON and SARIF output go to stderr too), colored
when stderr is a terminal.

```bash
kubelint check --fix - < deploy.yaml > deploy.fixed.yaml
```

The text is printed even when nothing was fixed. If the fixes fail, the original text
is printed and the run exits with code `2`, so the output file is never left empty.
