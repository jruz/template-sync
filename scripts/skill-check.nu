use std/log

def main []: nothing -> nothing {
    if $env.CI? != null {
        print 'Skipping shared skill check in CI.'
        return
    }

    let shared = ($env.HOME | path join dev projects agent-config skills template)
    let result = (^git diff --no-index --exit-code --stat -- skills/template $shared | complete)
    print --no-newline $result.stdout
    if ($result.stderr | is-not-empty) {
        log error $result.stderr
    }
    if $result.exit_code != 0 {
        log error 'Skill sync check failed; run just skill-sync to refresh the shared copy.'
        exit $result.exit_code
    }

    log info 'Shared template skill is in sync.'
}
