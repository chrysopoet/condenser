# Peak memory for a plain log

`poet-eval` measurement `condenser-stream`, macOS, release CLI, default budget, 2026-12-22. Input was the output of `seq 200000` with or without one additional line `error: build failed`. Setup prepared the input before execution. Each run executed `target/release/poet-filter filter --format plain` with redirected stdin and discarded stdout. Three runs per case were interleaved with a 10-second limit. All twelve completed.

| Input | Original median (range), MiB | Streaming median (range), MiB |
| --- | --- | --- |
| Passing | 23.062 (22.812–24.828) | 2.562 (2.562–2.562) |
| Late failure | 22.828 (22.812–23.062) | 2.594 (2.562–2.594) |

Read the summaries with `poet-eval summary --measurement condenser-stream --batch 20261222T141612-79e4 --observation peak_memory` and the same command with batch `20261222T142045-3ca5`. This comparison covers short numbered lines on this host. It does not establish a bound for unbounded lines, retained failures or a Go test package with unresolved verdicts.
