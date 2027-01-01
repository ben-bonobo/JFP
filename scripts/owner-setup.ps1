# One-time setup for the repository owner: makes the release signing key and switches on
# Dependabot's security alerts and fixes. main's protection itself is the "Protect main" ruleset,
# recorded in .github/rulesets/main.json.
#   cd C:\Projects\JFP; git switch main; git pull; ./scripts/owner-setup.ps1
# Needs Git for Windows (it brings openssl) and the GitHub CLI, signed in as the owner (gh auth login).
# First setup only: once a release is signed, replace the key as SECURITY.md says instead.
# Safe to run again: each run makes a fresh key and a fresh pull request, and stops at the first problem.
$ErrorActionPreference = 'Stop'
$repo = 'ben-bonobo/JFP'
Set-Location (Split-Path $PSScriptRoot)

# Native programs don't stop PowerShell when they fail, so every call goes through this.
function Run([string]$what) {
  $out = & $args[0] @($args | Select-Object -Skip 1)
  if ($LASTEXITCODE) { throw "$what failed (exit code $LASTEXITCODE)." }
  $out
}
function Need([bool]$ok, [string]$fix) { if (-not $ok) { throw $fix } }

# 1. Check everything before changing anything.
Need ([bool](Get-Command git -ErrorAction SilentlyContinue)) 'Git is missing. Install Git for Windows, then run this again.'
Need ([bool](Get-Command gh -ErrorAction SilentlyContinue)) 'The GitHub CLI is missing: winget install GitHub.cli'
$openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
if (-not $openssl) { $openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe' }
Need (Test-Path $openssl) 'openssl was not found. Install Git for Windows, then run this again.'
gh auth status *> $null
Need ($LASTEXITCODE -eq 0) 'Sign in to GitHub first: gh auth login'
Need ([bool](git config user.name) -and [bool](git config user.email)) 'Tell Git who you are first: git config --global user.name "Your Name"; git config --global user.email "you@example.com"'
Need (-not (git status --porcelain)) 'This folder has changes that are not committed. Commit or undo them, then run this again.'
Need (Test-Path scripts/update-key.pub.pem) 'This copy of JFP is too old. Run: git switch main; git pull'
$signed = Run 'Reading the releases' gh release list --repo $repo --limit 100 --json tagName --jq '.[].tagName' |
  Where-Object { (Run 'Reading a release' gh release view $_ --repo $repo --json assets --jq '.assets[].name') -contains 'JFP.exe.sig' }
Need (-not $signed) "Release $($signed | Select-Object -First 1) is already signed. Replace the key as SECURITY.md says; this script would lock every copy out of updates."
Run 'Updating main' git switch main | Out-Null
Run 'Updating main' git pull --ff-only | Out-Null

# 2. Dependabot: alerts first, because GitHub refuses automatic fixes without them.
Run 'Turning on security alerts' gh api -X PUT "repos/$repo/vulnerability-alerts" | Out-Null
Run 'Turning on security fixes' gh api -X PUT "repos/$repo/automated-security-fixes" | Out-Null
Run 'Deleting merged branches' gh api -X PATCH "repos/$repo" -F delete_branch_on_merge=true | Out-Null
'ok  Dependabot alerts and fixes on, merged branches deleted'

# 3. A new key. Its public half goes in through a pull request; the private half goes straight
#    into the repository's secrets and is deleted here. Every JFP built from then on trusts it.
$branch = "release-key-$(Get-Date -Format yyyyMMdd-HHmmss)"
$key = Join-Path ([IO.Path]::GetTempPath()) "jfp-update-key-$(Get-Random).pem"
try {
  Run 'Making the key' $openssl genpkey -algorithm ed25519 -out $key | Out-Null
  Run 'Making the key' $openssl pkey -in $key -pubout -out scripts/update-key.pub.pem | Out-Null
  Run 'Making a branch' git switch -c $branch | Out-Null
  Run 'Committing the public key' git add scripts/update-key.pub.pem | Out-Null
  Run 'Committing the public key' git commit -m 'New release signing key' | Out-Null
  Run 'Pushing the branch' git push -u origin $branch | Out-Null
  $pr = Run 'Opening the pull request' gh pr create --repo $repo --base main --head $branch --title 'New release signing key' --body 'Public half of the key now in the JFP_UPDATE_KEY secret. Made by scripts/owner-setup.ps1.'
  Get-Content $key -Raw | gh secret set JFP_UPDATE_KEY --repo $repo
  if ($LASTEXITCODE) { throw "Saving the secret failed. Close $pr and run this again." }
} finally {
  Remove-Item $key -ErrorAction SilentlyContinue
  git switch main *> $null
}
'ok  key saved as the secret JFP_UPDATE_KEY'
"Merge $pr once its checks are green. Releases are signed from then on."
