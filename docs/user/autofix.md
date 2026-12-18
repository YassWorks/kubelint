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

In human output, a finding with a fix has a note naming the flags that apply it, and the
summary line counts them:

```console
$ kubelint check k8s/
...
   = help: quote the value: `value: "8080"`
   = note: fixable with `--fix`
   = note: rule `non-string-env-value`
...
Found 2 errors and 2 warnings, 2 fixable with `--fix`. Checked 1 file and 2 objects in 15ms.
```

`kubelint rules` shows which rules offer fixes, in its `FIX` column, and
`kubelint rule <CODE>` says it on the rule's page.

## Safe and unsafe fixes

- A **safe** fix keeps the manifest's meaning: the object the API server receives is
  the one the file already spells out. Quoting `value: 8080` as `value: "8080"` (KL1009)
  is safe, because a Kubernetes env value is a string and the characters stay the same.
- An **unsafe** fix may change what the manifest means: it picks one reading among
  several, adds a field or changes what a container may do. Renaming `replica` to
  `replicas` (KL1101) is unsafe, because the suggestion is a guess. Setting
  `allowPrivilegeEscalation: false` (KL2002) is unsafe, because a process that gains
  root through a setuid binary such as `sudo` no longer can, and setting
  `readOnlyRootFilesystem: true` (KL2009) is unsafe, because a container that writes
  outside its volumes fails.

`--fix` applies safe fixes only. `--fix --unsafe-fixes` applies both, so read the
changes before you commit them, or look at them first with
`--diff --unsafe-fixes`. `--unsafe-fixes` without `--fix` or `--diff` is an error.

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
- A file with bytes that do not decode (KL0004) is not fixed, because writing it back
  would replace those bytes with `�`. A UTF-16 file is written back in UTF-16, with its
  byte order mark, while `--diff` prints its diff in UTF-8.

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

## Seeing the fixes first

`kubelint check --diff` computes the fixes `--fix` would apply and prints them as a
unified diff on stdout, without changing any file. It prints no findings, and a count
on stderr (`Would fix 2 findings in 1 file.`, or `Nothing to fix.`).

```console
$ kubelint check --diff k8s/
--- k8s/web.yaml
+++ k8s/web.yaml
@@ -8,7 +8,7 @@
       image: nginx:1.27
       env:
         - name: PORT
-          value: 8080
+          value: "8080"
         - name: DEBUG
           value: "true"
 ---
Would fix 1 finding in 1 file.
```

It exits with `1` when some file would change and `0` when none would, so a CI step can
check that a pull request leaves nothing to fix, whatever `fail-on` says. A file whose
fixes fail gets no diff and makes the run exit with `2`. `--diff` cannot be combined
with `--fix`, `--format` or `--fail-on`. For files below the directory kubelint ran in,
the diff applies with `patch -p0` from that directory; a path with `..` or an absolute
path does not.

## In the editor

`kubelint server` offers each fix as a quick fix, next to a comment that silences the
rule on that line. An unsafe fix says so in its title. See
[editors](editors.md#quick-fixes). Its `source.fixAll.kubelint` action applies every
safe fix of the file, as `--fix` does ([fix all](editors.md#fix-all)).

## Standard input

With `-`, `--fix` works as a filter: the fixed text goes to stdout and the findings to
stderr, in the format you chose (so JSON and SARIF output go to stderr too), colored
when stderr is a terminal.

```bash
kubelint check --fix - < deploy.yaml > deploy.fixed.yaml
```

The text is printed even when nothing was fixed. If the fixes fail, the original text
is printed and the run exits with code `2`, so the output file is never left empty.
With `--diff`, standard input is named `<stdin>` in the diff headers.
