#!/usr/bin/env bash
# Deletes the claude/* branches that GitHub did not delete after a merge: those with no
# open pull request and no commit in the last $MIN_AGE_HOURS hours, so a branch a
# running session just pushed is kept. With DRY_RUN=true it only lists them.
set -euo pipefail

cutoff="$(date -u -d "-${MIN_AGE_HOURS} hours" +%s)"
open_heads="$(gh api --paginate "repos/$GITHUB_REPOSITORY/pulls?state=open&per_page=100" \
  --jq '.[] | select(.head.repo.full_name == env.GITHUB_REPOSITORY) | .head.ref')"
branches="$(gh api --paginate "repos/$GITHUB_REPOSITORY/branches?per_page=100" \
  --jq '.[].name | select(startswith("claude/"))')"

for branch in $branches; do
  if grep -qxF "$branch" <<< "$open_heads"; then
    echo "keep   $branch (open pull request)"
    continue
  fi
  committed="$(gh api "repos/$GITHUB_REPOSITORY/commits/$branch" --jq '.commit.committer.date')"
  if [ "$(date -u -d "$committed" +%s)" -gt "$cutoff" ]; then
    echo "keep   $branch (commit at $committed)"
    continue
  fi
  if [ "$DRY_RUN" = true ]; then
    echo "would delete $branch"
  else
    gh api -X DELETE "repos/$GITHUB_REPOSITORY/git/refs/heads/$branch"
    echo "delete $branch"
  fi
done
