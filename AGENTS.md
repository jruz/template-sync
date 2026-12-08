# Agent instructions

`template-sync` keeps repositories in sync with their template repository.

## Architecture

- `src/main.rs`: entrypoint, argument parsing, and command dispatch.
- `src/commands/`: one thin module per command.
- `src/core/`: business logic.
- `src/core/sync/pipeline.rs`: the only way to write, format and record a sync.
- `src/libs/`: self-contained units that could be extracted into their own crate.
- `src/utils/`: small generic helpers.
- `tests/main.rs`: integration test entrypoint.
- `tests/commands/`: tests that run the binary, one file per command.
- `tests/utils/`: shared test helpers.
- `tests/data/bin/`: fake `gh` and `nix` on PATH for all CLI tests.
- `tests/data/failing/nix`: fake `nix` that fails.

## Layers

- `main.rs` calls `commands` and `utils`.
- `commands` calls `core` and `utils`.
- `core` calls `libs` and `utils`.
- `libs` calls `utils`.
- `utils` calls nothing.

## Skill maintenance

- `skills/template/SKILL.md` is the source of truth for the template skill.
- Keep it up to date when CLI usage or template workflows change.
- Keep the skill focused on usage rather than implementation details.
- Do not edit the global copy directly.
- `just skill-sync` Run after editing it.

## Development

- Use `justfile` and `.just/` recipes for development tasks.
- Run Cargo commands through `sandbox`.
- `just check` verifies formatting and lint rules.
- `just test` runs the test suite.
- Run `slop-detector` once before handing off completed code changes.

## Repository updates

- `.woodpecker/update-repositories.yml` runs the latest release on the `template-sync` cron.
- `just update-repositories-prs` lists open sync PRs and why they are not merging.
- `just update-repositories-runs` lists recent cron runs.
- `just update-repositories-report` summarizes a run's outcomes and groups its errors.

## Release

- Push the changes to `main` before starting a release.
- `just release bump <patch|minor|major>` starts a Woodpecker release from `origin/main`.
