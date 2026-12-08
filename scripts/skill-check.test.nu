use std/assert

def write-files [root: path, files: record]: nothing -> nothing {
    mkdir $root
    for file in ($files | transpose path content) {
        let destination = ($root | path join $file.path)
        mkdir ($destination | path dirname)
        $file.content | save $destination
    }
}

def check-fixture [shared: record, --ci, --missing-shared]: nothing -> record {
    const CHECKER = path self skill-check.nu
    let root = (mktemp --directory)
    let home = ($root | path join home)
    let destination = ($home | path join dev projects agent-config skills template)
    write-files ($root | path join skills template) {'SKILL.md': 'current', '.hidden': 'hidden'}
    if not $missing_shared {
        write-files $destination $shared
    }
    let result = (do {
        cd $root
        $env.HOME = $home
        hide-env --ignore-errors CI
        if $ci {
            $env.CI = 'true'
        }
        ^$nu.current-exe $CHECKER | complete
    })
    let unchanged = if $missing_shared {
        not ($destination | path exists)
    } else {
        $shared | transpose path content | all {|file|
            (open --raw ($destination | path join $file.path)) == $file.content
        }
    }
    rm --recursive $root
    assert $unchanged
    $result | update stdout { ansi strip } | update stderr { ansi strip }
}

def assert-drift [result: record]: nothing -> nothing {
    assert ($result.exit_code != 0)
    assert ($result.stderr | str contains 'just skill-sync')
}

def test-matching-shared-skill []: nothing -> nothing {
    let result = (check-fixture {'SKILL.md': 'current', '.hidden': 'hidden'})
    assert equal $result.exit_code 0
    assert ($result.stderr | str contains 'Shared template skill is in sync.')
}

def test-changed-shared-file []: nothing -> nothing {
    let result = (check-fixture {'SKILL.md': 'outdated', '.hidden': 'hidden'})
    assert-drift $result
    assert ($result.stdout | str contains 'SKILL.md')
}

def test-missing-shared-file []: nothing -> nothing {
    let result = (check-fixture {'.hidden': 'hidden'})
    assert-drift $result
    assert ($result.stdout | str contains 'SKILL.md')
}

def test-extra-shared-file []: nothing -> nothing {
    let result = (check-fixture {'SKILL.md': 'current', '.hidden': 'hidden', 'extra.md': 'extra'})
    assert-drift $result
    assert ($result.stdout | str contains 'extra.md')
}

def test-changed-hidden-file []: nothing -> nothing {
    let result = (check-fixture {'SKILL.md': 'current', '.hidden': 'outdated'})
    assert-drift $result
    assert ($result.stdout | str contains '.hidden')
}

def test-missing-shared-checkout []: nothing -> nothing {
    let result = (check-fixture {} --missing-shared)
    assert-drift $result
    assert ($result.stderr | str contains 'error:')
}

def test-ci-without-shared-checkout []: nothing -> nothing {
    let result = (check-fixture {} --ci --missing-shared)
    assert equal $result.exit_code 0
    assert equal $result.stdout "Skipping shared skill check in CI.\n"
    assert equal $result.stderr ''
}
