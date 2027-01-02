# GitHub

How the repositories of Midmari are set up. The owner applies these settings by hand or with the commands below. No workflow changes them.

## The repositories

The organization is `MidmariHQ`, on the Free plan.

| Repository | Visibility | For |
|---|---|---|
| `midmari` | Private | The code, the checks, and the builds |
| `packages` | Public | Downloads, the Linux repositories, release texts, the terms of the app, and reports of problems |
| `homebrew-tap` | Public | The cask, with which Homebrew installs the app on a Mac and on Linux |
| `midmarihq.github.io` | Public | The website, [midmari.rekiba.me](https://midmari.rekiba.me) |
| `.github` | Public | The page of the organization, and how to report a security problem |

`midmari` builds the files of a release and sends them to `packages`. [Decision 0030](adr/0030-public-repository-for-downloads.md) says why.

## The workflows of this repository

| Workflow | Starts | What it does |
|---|---|---|
| `Checks` | With a pull request that changes more than the docs | `make check` and pictures on Linux, and clippy on Windows |
| `Weekly` | On Monday, or by hand | `make check` on macOS, Linux, and Windows. It saves the caches that the pull requests read |
| `Release` | With a push to `main`, or by hand for a trial | See [Release](release.md) |
| `Stores` | With each release, or by hand | Builds the apps for the iPhone and the Mac, sends them to App Store Connect, and makes their versions there. By hand, it can also send the versions to the review. See [Release](release.md#send-the-app-to-the-app-store) |

A private repository on the Free plan has $12 of computer time a month and 500 MB for the files of a run. A minute on macOS costs about ten times as much as one on Linux. So macOS runs once a week, and a run keeps its files for one to three days.

`Checks` and `Weekly` share one cache of compiled libraries for each system, and `Release` has its own. Only a run on `main` saves a cache. GitHub deletes one that nothing used for seven days, and a new version of Rust starts a new one.

## Settings of the organization

On the page of the organization, under Settings, then Authentication security: require two-factor authentication. GitHub has no command for it.

```sh
O=MidmariHQ
gh api -X PATCH "orgs/$O" -f default_repository_permission=none \
  -F members_can_create_public_repositories=false -F members_can_create_private_repositories=false \
  -F members_can_create_pages=true
gh api -X PATCH "orgs/$O" -F members_can_create_private_pages=false
gh api -X PUT "orgs/$O/actions/permissions" \
  -f enabled_repositories=all -f allowed_actions=all -F sha_pinning_required=true
gh api -X PUT "orgs/$O/actions/permissions/workflow" \
  -f default_workflow_permissions=read -F can_approve_pull_request_reviews=true
```

The setting for Pages also counts for the owner, so it stays on for public sites.

release-please opens a pull request, so workflows may do that. A list of allowed actions works only in public repositories, so each action is pinned to a commit in its place.

## Settings of every repository

Squash is the only way to merge, and the title of the pull request becomes the commit subject. release-please reads it.

```sh
R=MidmariHQ/midmari    # then packages, homebrew-tap, midmarihq.github.io, and .github
gh api -X PATCH "repos/$R" \
  -F allow_squash_merge=true -F allow_merge_commit=false -F allow_rebase_merge=false \
  -f squash_merge_commit_title=PR_TITLE -f squash_merge_commit_message=PR_BODY \
  -F delete_branch_on_merge=true -F allow_update_branch=true -F has_wiki=false -F has_projects=false
gh api -X PUT "repos/$R/vulnerability-alerts"
gh api -X PUT "repos/$R/automated-security-fixes"
```

## Settings of `midmari`

The release workflow finds the public repository in a variable:

```sh
gh variable set PUBLIC_REPOSITORY --repo MidmariHQ/midmari --body MidmariHQ/packages
```

### The keys for Apple

`Release` and `Stores` sign the app. They find the keys in the secrets of the repository, and stop when one is missing. Git ignores the folder `secrets/ios`, which holds one file for each secret:

| File | Secret | What it is |
|---|---|---|
| `apple-distribution.p12` | `APPLE_DISTRIBUTION` | Certificate and key for the apps in the store |
| `mac-installer.p12` | `APPLE_MAC_INSTALLER` | Certificate and key for the package that the Mac App Store takes |
| `developer-id.p12` | `APPLE_DEVELOPER_ID` | Certificate and key for the download for a Mac |
| `p12-password.txt` | `APPLE_P12_PASSWORD` | The password of the three files above |
| `app-store.mobileprovision` | `APPLE_PROFILE_IPHONE` | The profile "Midmari App Store" |
| `app-store-lasting.mobileprovision` | `APPLE_PROFILE_LASTING` | The profile "Midmari Lasting App Store" |
| `mac-app-store.provisionprofile` | `APPLE_PROFILE_MAC` | The profile "Midmari Mac App Store" |
| `api-key.p8` | `APP_STORE_CONNECT_KEY` | The key that sends files to Apple |
| `api-key-id.txt` | `APP_STORE_CONNECT_KEY_ID` | The ID of that key |
| `api-issuer-id.txt` | `APP_STORE_CONNECT_ISSUER_ID` | The ID of the team that made it |

This gives all of them to GitHub, and shows none:

```sh
scripts/apple-secrets.sh send
```

Each secret holds its file in base64, so set it with this command and not by hand. The certificates and the profiles end after one year. A new certificate needs new profiles.

### No rule for `main`

The Free plan has no rule for `main` in a private repository. The hooks of `make setup` check each commit, and a pull request shows its checks, but GitHub does not stop a merge.

## Settings of the public repositories

Run these after the first push. They are for `packages`, `homebrew-tap`, `midmarihq.github.io`, and `.github`:

```sh
R=MidmariHQ/packages    # then homebrew-tap, midmarihq.github.io, and .github
gh api -X PUT "repos/$R/actions/permissions" \
  -F enabled=true -f allowed_actions=selected -F sha_pinning_required=true
gh api -X PUT "repos/$R/actions/permissions/selected-actions" \
  -F github_owned_allowed=true -F verified_allowed=false
gh api -X PUT "repos/$R/actions/permissions/workflow" \
  -f default_workflow_permissions=read -F can_approve_pull_request_reviews=false
gh api -X PUT "repos/$R/private-vulnerability-reporting"
gh api -X PATCH "repos/$R" --input - <<'EOF'
{ "security_and_analysis": {
    "secret_scanning": { "status": "enabled" },
    "secret_scanning_push_protection": { "status": "enabled" } } }
EOF
gh api -X POST "repos/$R/rulesets" --input - <<'EOF'
{
  "name": "main",
  "target": "branch",
  "enforcement": "active",
  "bypass_actors": [],
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    { "type": "required_linear_history" },
    { "type": "pull_request", "parameters": {
        "required_approving_review_count": 0,
        "dismiss_stale_reviews_on_push": true,
        "require_code_owner_review": false,
        "require_last_push_approval": false,
        "required_review_thread_resolution": true,
        "allowed_merge_methods": ["squash"] } },
    { "type": "required_status_checks", "parameters": {
        "strict_required_status_checks_policy": true,
        "required_status_checks": [ { "context": "pre-commit" } ] } }
  ]
}
EOF
```

In `homebrew-tap`, leave out the rules `pull_request` and `required_status_checks`, because the release workflow writes the cask to `main`.

`pre-commit` is the name of the job in `checks.yml` there. A pull request needs no approval, because nobody can approve their own.

## The website

The workflow `Pages` of `midmarihq.github.io` puts the website online after each change on `main`. Turn on GitHub Pages before the first push:

```sh
gh api -X POST repos/MidmariHQ/midmarihq.github.io/pages -f build_type=workflow
```

The website has the address `midmari.rekiba.me`, and the downloads in `packages` have `apps.midmari.rekiba.me`. GitHub sends each visitor of `midmarihq.github.io` to these addresses. Do these steps in this order, so nobody else can take the address in between:

1. On the page of the organization, under Settings, then Pages, add the domain `rekiba.me`, and then `midmari.rekiba.me`, because each one covers only the names directly below it. Put the TXT record that GitHub shows for each into the DNS, leave it there, and press "Verify".
2. Give each site its address:
   ```sh
   gh api -X PUT repos/MidmariHQ/midmarihq.github.io/pages -f cname=midmari.rekiba.me
   gh api -X PUT repos/MidmariHQ/packages/pages -f cname=apps.midmari.rekiba.me
   ```
3. In the DNS of the domain, add two CNAME records, with the names `midmari` and `apps.midmari`. Both have the target `midmarihq.github.io`. In Cloudflare, set them to "DNS only", because GitHub gets the certificate itself.
4. When GitHub has the certificate, which can take a day, turn on HTTPS. The commands that install Midmari need it, and so do the downloads:
   ```sh
   gh api -X PUT repos/MidmariHQ/midmarihq.github.io/pages -F https_enforced=true
   gh api -X PUT repos/MidmariHQ/packages/pages -F https_enforced=true
   ```

## The downloads

The workflow `Downloads` of `packages` puts the files of each release on `apps.midmari.rekiba.me`, and builds the Linux repositories there. Do this before the first release:

1. Turn on GitHub Pages, and let a release put files there. Without the second command, only `main` can:
   ```sh
   R=MidmariHQ/packages
   gh api -X POST "repos/$R/pages" -f build_type=workflow
   gh api -X POST "repos/$R/environments/github-pages/deployment-branch-policies" -f name='v*' -f type=tag
   ```
2. Create the key that signs the repositories, and give it to the workflow:
   ```sh
   export GNUPGHOME=$(mktemp -d)
   gpg --batch --passphrase '' --quick-generate-key 'Midmari packages' rsa4096 sign never
   mkdir -p -m 700 secrets
   (umask 077 && gpg --armor --export-secret-keys > secrets/packages-signing-key.asc)
   gh secret set PACKAGES_SIGNING_KEY --repo MidmariHQ/packages < secrets/packages-signing-key.asc
   ```
3. Put a copy of `secrets/packages-signing-key.asc` in your password manager. Then delete the folder in `GNUPGHOME`.

Git ignores the folder `secrets`. To restore the key, run the last command of step 2 again.

Each system that uses a repository trusts this key only. With a new key, every person has to add the repository again. Without the secret, the workflow stops.

## The token for a release

The [Octo STS app](https://github.com/apps/octo-sts) is installed on `packages` and `homebrew-tap`, and on no other repository. It gives a token to a workflow that fits the rule of the repository. Both have the same rule, in the file `.github/chainguard/release.sts.yaml`:

```yaml
issuer: https://token.actions.githubusercontent.com
subject: <prefix>:ref:refs/heads/main
claim_pattern:
  job_workflow_ref: MidmariHQ/midmari/\.github/workflows/release\.yml@refs/heads/main
permissions:
  contents: write
```

The prefix has the IDs of the organization and of `midmari`, so a new repository with the same name gets no token. This command prints it:

```sh
gh api repos/MidmariHQ/midmari/actions/oidc/customization/sub --jq .sub_claim_prefix
```

A new name for the workflow or for `main` needs the same change in the rule.
