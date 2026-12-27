# Published reports

This branch is written by CI only; don't push to it by hand. It holds the
latest verification reports of `master`, which the
[Comline Observatory](https://comlineproject.github.io/observatory/) charts
from this branch's history:

- `formatter.fuzz.json`: seconds, executions, corpus and findings of each
  target in `fuzz/`, from `.github/workflows/fuzz.yml` on a push to `master`
  that touches the formatter. The nightly run doesn't publish: a report is a
  version of the code it measured.
- `formatter.coverage.json`: line and function coverage of the formatter's own
  tests, from `.github/workflows/reports.yml` on every push to `master`, as
  the next one.
- `formatter.compile.json`: how long a clean release build of the formatter
  takes, its dependencies included.

Each report names the `master` commit it measured. Every publish is one commit
here, so `git log -- formatter.fuzz.json` is the series. The publishing step
is langsframew's `publish-report` action.
