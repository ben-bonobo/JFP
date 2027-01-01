# One-time setup for the repository owner, after the pull request that added it is merged:
# a new release signing key, and the rest of main's protection. First setup only: it replaces every key in
# scripts/update-key.pub.pem. To replace a key that releases were already signed with, follow SECURITY.md.
#   cd C:\Projects\JFP; git pull; ./scripts/owner-setup.ps1
# Needs Git for Windows (for openssl) and the GitHub CLI, signed in as the owner (gh auth login).
$ErrorActionPreference = 'Stop'
$repo = 'ben-bonobo/JFP'
Set-Location (Split-Path $PSScriptRoot)
$openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
if (-not $openssl) { $openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe' }
if (-not (Test-Path $openssl)) { throw 'openssl was not found. Install Git for Windows, then run this again.' }
gh auth status *> $null
if ($LASTEXITCODE) { throw 'Sign in to GitHub first: gh auth login' }
if (-not (Test-Path scripts/update-key.pub.pem)) { throw 'Run this from an up-to-date clone of JFP: git pull' }

# 1. A new release key. The private half goes straight into the repository's secrets and is deleted here;
#    the public half is committed, and every JFP built from then on checks updates against it.
$key = Join-Path ([IO.Path]::GetTempPath()) "jfp-update-key-$(Get-Random).pem"
try {
  & $openssl genpkey -algorithm ed25519 -out $key
  if ($LASTEXITCODE) { throw 'openssl could not make a key' }
  & $openssl pkey -in $key -pubout -out scripts/update-key.pub.pem
  Get-Content $key -Raw | gh secret set JFP_UPDATE_KEY --repo $repo
  if ($LASTEXITCODE) { throw 'Could not save the secret' }
} finally {
  Remove-Item $key -ErrorAction SilentlyContinue
}
'ok  release key saved as the secret JFP_UPDATE_KEY'

# 2. main: pull request with green check, dependencies and windows; no force-push or deletion.
$id = (gh api "repos/$repo/rulesets" | ConvertFrom-Json | Where-Object name -eq 'Protect main').id
if ($id) { gh api -X PUT "repos/$repo/rulesets/$id" --input .github/rulesets/main.json | Out-Null }
else { gh api -X POST "repos/$repo/rulesets" --input .github/rulesets/main.json | Out-Null }
gh api -X PATCH "repos/$repo" -F delete_branch_on_merge=true | Out-Null
gh api -X PUT "repos/$repo/automated-security-fixes" | Out-Null
'ok  main protected, merged branches deleted, Dependabot security fixes on'

# 3. The public key goes in through a pull request, like any change.
$branch = "release-key-$(Get-Date -Format yyyyMMdd-HHmm)"
git switch -c $branch
git add scripts/update-key.pub.pem
git commit -m 'New release signing key' | Out-Null
git push -u origin $branch
gh pr create --repo $repo --head $branch --title 'New release signing key' --body 'Public half of the key now in the JFP_UPDATE_KEY secret. Made by scripts/owner-setup.ps1.'
'Merge that pull request once its checks are green. Releases are signed from then on.'
