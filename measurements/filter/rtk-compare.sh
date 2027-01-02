#!/bin/sh
# One group of the comparison of poet-filter with RTK (ADR format-and-budget). Usage:
#   rtk-compare.sh rtk|poet-filter
# Builds a fixture crate in a temporary folder, runs the same three commands through the
# group's filter, and prints one poet-eval run per command as a JSON line. Run from the
# repository's root, with RTK on the PATH.
set -eu

group="$1"
root="$(pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

poet_filter="cargo run -q --release --manifest-path $root/crates/poet-filter-cli/Cargo.toml --"

cd "$work"
cargo new -q --vcs none fixture
cd fixture
{
  echo 'pub fn value() -> u32 { 1 }'
  echo 'fn unused() {}'
  echo '#[cfg(test)] mod tests {'
  echo '    use super::*;'
  n=0
  while [ "$n" -lt 300 ]; do
    echo "    #[test] fn passes_$n() { assert_eq!(value(), 1); }"
    n=$((n + 1))
  done
  echo '    #[test] fn broken() { assert_eq!(value(), 2); }'
  echo '}'
} > src/lib.rs

# Each row: the label, the command, the tool's own filter line, the failure pattern, and the
# count of lines the pattern marks in the raw output.
run_one() {
  label="$1"; raw_cmd="$2"; filter_cmd="$3"; pattern="$4"
  raw="$(sh -c "$raw_cmd" 2>&1 || true)"
  if [ "$group" = rtk ]; then
    out="$(sh -c "$filter_cmd" 2>&1 || true)"
  else
    out="$(sh -c "$raw_cmd" 2>&1 | $poet_filter filter --command "$label" 2>/dev/null || true)"
  fi
  total="$(printf '%s\n' "$raw" | grep -cE "$pattern" || true)"
  kept="$(printf '%s\n' "$out" | grep -cE "$pattern" || true)"
  chars="$(printf '%s' "$out" | wc -m | tr -d ' ')"
  python3 - "$label" "$group" "$chars" "$kept" "$total" <<'EOF'
import json, os, platform, sys
label, group, chars, kept, total = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
print(json.dumps({
    "measurement": "poet-filter-vs-rtk",
    "group": group,
    "conditions": {"task": label, "arch": platform.machine(), "os": platform.system().lower()},
    "observations": [
        {"kind": "number", "name": "output_chars", "unit": "chars", "value": chars, "better": "lower"},
        {"kind": "number", "name": "failure_lines_kept", "unit": "lines", "value": kept, "better": "higher"},
        {"kind": "number", "name": "failure_lines_total", "unit": "lines", "value": total, "better": "none"},
    ],
}))
EOF
}

if [ "$group" = rtk ]; then
  run_one "cargo test" "cargo test -q" "rtk test cargo test -q" "FAILED|panicked"
  run_one "cargo build" "cargo build" "rtk err cargo build" "^warning|^error"
  run_one "grep -rn" "grep -rn 'fn ' src" "rtk grep 'fn ' src" "fn broken"
else
  run_one "cargo test" "cargo test -q" "" "FAILED|panicked"
  run_one "cargo build" "cargo build" "" "^warning|^error"
  run_one "grep -rn" "grep -rn 'fn ' src" "" "fn broken"
fi
