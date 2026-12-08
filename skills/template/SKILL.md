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

Run `template-sync new PROJECT` from the parent directory for interactive creation.

For automation, supply every option:

```sh
template-sync new PROJECT --owner jruz --template rust --visibility private \
  --description 'Project description' --topics cli,rust --non-interactive --yes
```

- Use `--template typescript` for TypeScript projects.
- Pass `--description ''` or `--topics ''` to leave those fields empty.
- Get approval before using `--yes`.
- `--yes` approves remote creation, settings application and the initial push.
- If creation fails, inspect the remote repository and local checkout before retrying.
- Partial repositories are not deleted.
