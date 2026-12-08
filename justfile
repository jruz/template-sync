mod rust '.just/rust.just'

mod just '.just/just.just'

mod git '.just/git.just'

check:
    just skill-check
    just just::fmt-check
    just oxfmt::fmt-check
    just rust::check

fix:
    just just::fmt-fix
    just oxfmt::fmt-fix
    just rust::fix

setup:
    direnv allow
    just git::hooks-setup

install:
    just rust::install

test:
    just rust::test
    just nushell::test

run *ARGS='':
    just rust::run {{ ARGS }}

skill-check:
    nu scripts/skill-check.nu

skill-sync:
    rsync --archive --delete \
        skills/template/ \
        "$HOME/dev/projects/agent-config/skills/template/"

mod tools '.just/tools.just'

mod oxfmt '.just/oxfmt.just'

[positional-arguments]
release +ARGS:
    nu scripts/release.nu "$@"

new-demo $DEMO_TEMPLATE:
    #!/usr/bin/env nu
    use std/log
    let demos = {rust: rust, typescript: ts}
    let suffix = ($demos | get $env.DEMO_TEMPLATE)
    if ('tmp' | path expand) != ([(pwd) tmp] | path join) {
        log error 'Refusing to use a symlinked tmp directory'; exit 1
    }
    cd tmp
    let repo = [$"template-sync-($suffix)-demo" --owner jruz --yes]
    let flags = [--template $env.DEMO_TEMPLATE --visibility private
        --topics demo --description 'Template sync demo']
    ^template-sync new ...$repo ...$flags --non-interactive

[positional-arguments]
new-delete CONFIRM:
    nu scripts/new-delete.nu "$@"

update-repositories-runs LIMIT='10':
    nu scripts/update-repositories.nu runs --limit {{ LIMIT }}

update-repositories-prs:
    nu scripts/update-repositories.nu prs

[positional-arguments]
update-repositories-report *PIPELINE:
    nu scripts/update-repositories.nu report "$@"

mod nushell '.just/nushell.just'
