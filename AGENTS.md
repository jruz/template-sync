# Agent instructions

`template-sync` keeps repositories in sync with their template repository.

## Architecture

- `src/main.rs`: argument parsing and command dispatch.
- `src/commands/`: one thin module per command.
- `src/core/`: business logic.
- `src/core/sync/pipeline.rs`: the only way to write, format and record a sync.
- `src/libs/`: self-contained units that could be extracted into their own crate.
- `src/utils/`: small generic helpers.
- Follow the layer rules in `scripts/architecture-check.nu`.

## Tests

- Add CLI tests in `tests/commands/` through `tests/main.rs`.
- Reuse the binary helpers in `tests/utils/binary.rs`.
- Use `tests/data/bin/` for fake commands on the CLI test PATH.

## Skill maintenance

- `skills/template/SKILL.md` is the source of truth for the template skill.
- Update it when CLI usage or template workflows change.
- Keep it focused on usage.
- Home Manager installs the skill from the same release as the CLI.
- Do not edit the global copy directly.

## Development

- Use the development recipes in `justfile` and `.just/`.
- Run `slop-detector` once before handing off completed code changes.

## Repository updates

- `.woodpecker/update-repositories.yml` runs the latest release on the `template-sync` cron.
- `just update-repositories-prs` lists open sync PRs and why they are not merging.
- `just update-repositories-runs` lists recent cron runs.
- `just update-repositories-report` summarizes a run's outcomes and groups its errors.

## Release

- Push the changes to `main` before starting a release.
- `just release bump <patch|minor|major>` starts a Woodpecker release from `origin/main`.
