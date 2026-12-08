---
name: template
description: Create and sync repositories with template-sync. Use when creating Rust or TypeScript projects, checking template drift, pulling synced files, or resolving REVIEW diffs.
---

# Template Sync

## File modes

The template's `template.json` assigns synced paths to these modes:

| Mode      | How it works                                                                    |
| --------- | ------------------------------------------------------------------------------- |
| `replace` | `pull` overwrites the file with the template version.                           |
| `merge`   | `pull` combines template content with project content. See merged files.        |
| `review`  | You apply relevant template changes manually. `pull` leaves the file untouched. |

## Merged files

### package.json

- The template manages `scripts`, `dependencies`, `devDependencies`, `engines`, `private`, and `type`.
- Existing versions in `dependencies`, `devDependencies`, and `engines` are kept.
- Plain `check` ignores differences in those versions.
- `check --drift` shows those differences.
- Missing entries get the template's values.
- Shared scripts get the template's values.
- Entries you added yourself are kept.
- An entry from the recorded template revision is removed if the current template still defines the section but no longer defines that entry.
- If the current template drops an entire section, the project keeps that section intact.
- Everything else, such as `name` and `version`, is yours.

### Cargo.toml

- The template manages `[build-dependencies]`, `[lints]`, and `[profile]`.
- Inside those sections, entries the template defines get the template's value.
- Entries you added yourself are kept.
- Entries the template stops defining are removed.
- `[package]` and `[dependencies]` are yours.

### .oxlintrc.json

- The TypeScript template installs its shared base config.
- Keep project lint plugins and rules in `.oxlintrc.json`.

### justfile

- Existing recipes use a three-way merge against the recorded template revision.
- Local edits are preserved when the template recipe has not changed.
- Nonoverlapping local and template edits are combined.
- Missing managed recipes are restored when unchanged upstream.
- Recipes you added yourself are kept.
- Conflicting edits stop `pull` before any files are written.
- Resolve the reported recipe against the template before retrying.
- Use `check --drift` to find local recipe changes that normal sync preserves.

### github-settings.json

- `branch_protection`, `actions`, `security`, and `labels` come from the template.
- Private repositories keep `"branch_protection": null` when already configured.
- `settings` gets the template's values, except `description`, `private`, and `is_template`.
- Private repositories without branch protection keep their `allow_auto_merge` setting.

### woodpecker-settings.yaml

- Everything is replaced by the template, except `repo`.

### Other files

- Lines above `# project entries below, everything above is managed by template-sync` come from the template.
- Lines below it are yours.

## Project overrides

To manage a synced file manually, add its path to the project's `review` array in `template-sync.json`:

```json
{
  "review": ["Dockerfile.rust", "renovate.json"]
}
```

- Entries override the template's mode for those paths.
- File paths match exactly.
- A trailing `/` covers synced files beneath that directory.
- Entries must match files already synced by the template.
- Remove a path to restore the template's mode.

## Sync workflow

`template-sync.json` records the template revision used as the project's baseline.

| Command                        | Use it to                                               |
| ------------------------------ | ------------------------------------------------------- |
| `template-sync check`          | List automatic sync changes and pending `REVIEW` paths. |
| `template-sync pull --dry-run` | Preview what a normal sync would change.                |
| `template-sync check --drift`  | Audit raw file differences from the current template.   |

1. Run `template-sync check` to list affected files by status.
2. Run `template-sync pull --dry-run` to preview automatic and upstream `REVIEW` diffs without writing files or advancing the revision.
3. Apply relevant `REVIEW` changes manually.
4. Run `template-sync pull`.
5. Run `template-sync check` and confirm `in sync`.

- `in sync` means normal sync has no pending changes.
- Preserved customizations can still differ from the current template.
- Automatic sync changes fail `check`.
- Review differences do not fail `check`.
- Advancing the revision acknowledges review changes you applied or skipped.
- `pull` preserves review files when the template deletes them.

## Drift audit

Run `template-sync check --drift` to inspect differences normal sync preserves.

- All template-managed files are included.
- Project review overrides are included.
- Diffs compare file contents directly without merging or consulting the recorded revision.
- Project customizations appear in the diffs.
- The command never writes files.
- Differences do not fail this informational audit.
- Matching files produce `no drift differences`.
- Use the audit to choose changes to apply manually.
- Use `pull --dry-run` to see which changes `pull` will apply.

## Apply repository settings

- After pulling changes to `github-settings.json`, run `github-settings plan` and review the changes before running `github-settings push`.
- After pulling changes to `woodpecker-settings.yaml`, run `woodpecker-settings plan` and review the changes before running `woodpecker-settings apply`.
- Run the corresponding plan command again to confirm no drift.

## Existing repositories

1. Follow the [GitHub migration guide](../github/migration.md) for Codeberg repositories moving to GitHub.
2. Run `template-sync init` from the repository root.
3. Run `github-settings pull` if `github-settings.json` is missing.
4. If `woodpecker-settings.yaml` is missing:
   1. Follow the [Woodpecker activation steps](../woodpecker/SKILL.md#activating-a-repo).
   2. Run `woodpecker-settings init`.
5. Commit the settings files.
6. Follow the [sync workflow](#sync-workflow).

## New projects

| Language   | Repository                                              |
| ---------- | ------------------------------------------------------- |
| Rust       | [jruz/template-rs](https://github.com/jruz/template-rs) |
| TypeScript | [jruz/template-ts](https://github.com/jruz/template-ts) |

Run `template-sync new PROJECT` from the parent directory. The wizard prompts for missing options and previews GitHub and Woodpecker settings before applying them.

For automation, pass every option and approve the changes:

```sh
template-sync new PROJECT --owner jruz --template rust --visibility private \
  --description 'Project description' --topics cli,rust --non-interactive --yes
```

- Authenticate `gh`, SSH, `github-settings`, `woodpecker-cli`, and `woodpecker-settings` first.
- Install `nix` to format the generated files with `nixpkgs#oxfmt`.
- Pass `--description ''` or `--topics ''` to leave those fields empty.
- Private repositories start without GitHub branch protection or auto-merge so they work on GitHub Free.
- Install `direnv` before creating a project.
- `just setup` enables Git hooks in the Rust checkout.
- `just setup` approves `.envrc` in both templates.
- `just setup` runs in the TypeScript checkout’s Nix shell.
- TypeScript setup needs Nix and Docker to install dependencies through sandboxed `pnpm`.
- Woodpecker is always activated before the first project push.
- The command commits and pushes the generated project to the default branch.
- Release secrets are not copied or provisioned.
- Changes to visibility or secrets make Woodpecker settings review-only during sync.
- If provisioning stops, inspect the remote and local checkout before finishing setup.
- The command does not delete partial repositories.
