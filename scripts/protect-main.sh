#!/usr/bin/env bash
# Repository settings that keep a bad change from reaching everyone who runs JFP. Needs admin rights.
# Run once: ./scripts/protect-main.sh      (GitHub CLI, signed in as the owner)
set -euo pipefail
repo=ben-bonobo/JFP
cd "$(dirname "$0")/.."
# main changes only through a pull request whose CI is green: a merge with a new version is a release for every user.
id="$(gh api "repos/$repo/rulesets" --jq '.[] | select(.name == "main") | .id')"
if [[ -n "$id" ]]; then
  gh api -X PUT "repos/$repo/rulesets/$id" --input .github/rulesets/main.json >/dev/null
else
  gh api -X POST "repos/$repo/rulesets" --input .github/rulesets/main.json >/dev/null
fi
# Merged branches disappear by themselves; Dependabot opens fixes for vulnerable dependencies.
gh api -X PATCH "repos/$repo" -F delete_branch_on_merge=true >/dev/null
gh api -X PUT "repos/$repo/automated-security-fixes" >/dev/null
echo "main is protected: pull request + green check, dependencies and windows."
