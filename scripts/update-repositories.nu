const REPO = 'jruz/template-sync'
const OWNER = 'jruz'
const BRANCHES = ['template-sync/template-rs' 'template-sync/template-ts']
const STEP = 'UPDATE-REPOSITORIES'
const RUN_FIELDS = "go-template={{range .}}{{.Number}}\t{{.Status}}\t{{.Started}}\t{{.Finished}}{{println}}{{end}}"
const PR_FIELDS = 'mergeStateStatus,autoMergeRequest,statusCheckRollup'

def epoch [seconds: string]: nothing -> datetime {
    ($seconds | into int) * 1_000_000_000 | into datetime
}

def run-row [run: record]: nothing -> record {
    let started = (epoch $run.started)
    let duration = match $run.status {
        running | pending => null
        _ => ((epoch $run.finished) - $started)
    }
    {
        pipeline: ($run.number | into int)
        status: $run.status
        started: $started
        duration: $duration
    }
}

def runs [limit: int]: nothing -> list<record> {
    let output = (^woodpecker-cli pipeline ls $REPO --event cron --limit $limit --output $RUN_FIELDS)
    let rows = ($output | lines | where ($it | is-not-empty))
    $rows
        | parse "{number}\t{status}\t{started}\t{finished}"
        | each {|run| run-row $run }
}

def open-prs [branch: string]: nothing -> list<record> {
    let found = (^gh search prs --owner $OWNER --state open --head $branch --json repository,number,createdAt,url)
    $found | from json
}

def check-state [check: record]: nothing -> string {
    match $check.__typename {
        StatusContext => $check.state
        _ => $check.conclusion
    }
}

def check-link [check: record]: nothing -> string {
    match $check.__typename {
        StatusContext => $check.targetUrl
        _ => $check.detailsUrl
    }
}

def pr-row [pr: record]: nothing -> record {
    let repository = $pr.repository.nameWithOwner
    let found = (^gh pr view $pr.number --repo $repository --json $PR_FIELDS)
    let view = ($found | from json)
    let checks = $view.statusCheckRollup
    let failing = ($checks | where (check-state $it) == FAILURE)
    let link = if ($failing | is-empty) { $pr.url } else { check-link $failing.0 }
    {
        repository: $repository
        pr: $pr.number
        opened: ($pr.createdAt | into datetime)
        merge: $view.mergeStateStatus
        checks: ($checks | each {|check| check-state $check } | uniq | str join ' ')
        auto_merge: ($view.autoMergeRequest != null)
        link: $link
    }
}

def blocks [text: string]: nothing -> list<record> {
    mut found = []
    for line in ($text | lines) {
        let header = ($line | parse --regex '^(?<repository>[\w.-]+/[\w.-]+): (?<first>.*)$')
        if ($header | is-not-empty) {
            let block = {repository: $header.0.repository, lines: [$header.0.first]}
            $found ++= [$block]
        } else if ($found | is-not-empty) {
            let last = ($found | last)
            let extended = ($last | update lines ($last.lines | append $line))
            $found = ($found | drop | append $extended)
        }
    }
    $found
}

def summary [line: string]: nothing -> string {
    let message = ($line | str trim --left --char ':' | str trim)
    $message | parse --regex '^(?<sentence>[^.]*\.?)' | get sentence | first
}

def outcome [block: record]: nothing -> record {
    let first = $block.lines.0
    if ($first | str starts-with 'error: ') {
        let command = ($first | str replace 'error: ' '')
        let failing = ($command | split row ' ' | first 3 | str join ' ')
        {
            repository: $block.repository
            outcome: error
            failing: $failing
            detail: (summary ($block.lines | last))
        }
    } else {
        {repository: $block.repository, outcome: $first, failing: null, detail: null}
    }
}

def error-groups [outcomes: list<record>]: nothing -> list<record> {
    let errors = ($outcomes | where outcome == error)
    $errors
        | group-by failing --to-table
        | each {|group|
            {
                failing: $group.failing
                count: ($group.items | length)
                repositories: ($group.items.repository | str join ' ')
                detail: $group.items.0.detail
            }
        }
}

# Monitor template updates across repositories
def main []: nothing -> string {
    help main
}

# Recent update-repositories cron runs
def "main runs" [
    --limit: int = 10 # Number of runs to show
]: nothing -> table {
    runs $limit
}

# Open template sync pull requests with their check state
def "main prs" []: nothing -> table {
    mut rows = []
    for branch in $BRANCHES {
        for pr in (open-prs $branch) {
            $rows ++= [(pr-row $pr)]
        }
    }
    $rows | sort-by opened
}

# Per-repository outcomes of one cron run, with errors grouped by failing command
def "main report" [
    pipeline?: int # Cron pipeline number, the latest run when omitted
]: nothing -> string {
    let number = if $pipeline == null { (runs 1).0.pipeline } else { $pipeline }
    let output = (^woodpecker-cli pipeline log show $REPO $number $STEP)
    let outcomes = (blocks $output | each {|block| outcome $block })
    let totals = ($outcomes | get outcome | uniq --count | rename outcome repositories)
    let active = ($outcomes | where outcome != skipped | select repository outcome)
    {
        pipeline: $number
        totals: $totals
        repositories: $active
        errors: (error-groups $outcomes)
    } | table --expand
}
