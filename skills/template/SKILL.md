---
name: template
description: Create and sync repositories with template-sync. Use when creating Rust or TypeScript projects, checking template drift, pulling synced files, or resolving REVIEW diffs.
---

# Template Sync

Use `template-sync --help` and `template-sync <command> --help` to discover commands and options.

## Sync a repository

1. Run `template-sync check` to list affected paths.
2. Run `template-sync pull --dry-run` to inspect automatic and upstream `REVIEW` diffs without writing files.
3. Apply relevant `REVIEW` changes manually and decide which to skip.
4. Run `template-sync pull` to apply automatic changes and record the template revision.
5. Run `template-sync check` and confirm `in sync`.

- `pull` leaves `REVIEW` files untouched.
- Recording the revision acknowledges review changes you applied or skipped.
- Automatic changes fail `check`.
- Review differences do not fail `check`.
- `in sync` means no pending sync changes, not identical template contents.
- Use `template-sync check --drift` to audit raw differences, including preserved customizations.
- Drift is informational.
- Use `pull --dry-run` to see what sync will apply.

## Keep a path manual

Add paths to the project's `review` array in `template-sync.json`:

```json
{
  "review": ["Dockerfile.rust", "renovate.json"]
}
```

- Use exact synced paths or a trailing `/` for a directory.
- Remove an entry to restore the template's sync mode.

## Apply repository settings

- After syncing `github-settings.json`, review `github-settings plan` before running `github-settings push`.
- After syncing `woodpecker-settings.yaml`, review `woodpecker-settings plan` before running `woodpecker-settings apply`.
- Run the corresponding plan command again to confirm no drift.

## Adopt an existing repository

1. Follow the [GitHub migration guide](../github/migration.md) for Codeberg repositories moving to GitHub.
2. Run `template-sync init` from the repository root.
3. Run `github-settings pull` if `github-settings.json` is missing.
4. If `woodpecker-settings.yaml` is missing, follow the [Woodpecker activation steps](../woodpecker/SKILL.md#activating-a-repo) and run `woodpecker-settings init`.
5. Commit the settings files.
6. Follow the sync workflow above.

## Create a project

Use `template-sync new` for new projects, including requests to initialize from a template.
Reserve `init` for adopting existing projects. Never scaffold manually.

1. Propose the repository name, owner, template, visibility, description and topics together.
2. Get one approval covering GitHub creation, settings, Woodpecker activation, template secret deployment, commit and push.
3. Run this from the empty project directory or one containing only `PLAN.md`.

```sh
template-sync new --owner jruz --template rust --visibility private \
  --description 'Project description' --topics cli,rust --non-interactive --yes
```

- Use the current folder name as the repository name.
- Add `--bare` to store the repository in `.git/` and check out `main/`.
- Run project commands from `main/` after bare creation.
- Use `--template typescript` for TypeScript.
- Pass empty strings for an intentionally blank description or topics.
- On failure inspect the local checkout and remote before retrying.

Confirm the settings and expected secret names in the result.
Run `template-sync check` inside the project.

Watch Woodpecker for the pushed commit.
Report the repository URL, settings, secrets by name, sync status and CI result.
