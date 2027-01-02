#!/bin/bash
# One arm of the task-success comparison (ADR format-and-budget). Usage: task-run.sh plain|condensed
# Each task is a small crate with one bug, a fixed prompt, and one headless agent session
# capped at $BUDGET_USD. A task passes when cargo test succeeds afterwards, checked with the real
# cargo. The condensed arm runs cargo through a shim that pipes its output through poet-filter.
# Prints one poet-eval run per task as a JSON line. Run from the repository's root.
set -u

arm="$1"
case "$arm" in plain|condensed) ;; *) echo "usage: task-run.sh plain|condensed" >&2; exit 2 ;; esac
root="$(pwd)"
budget="0.40"
model="claude-haiku-5-5"
manifest="$root/crates/poet-filter-cli/Cargo.toml"

real_cargo="$(command -v cargo)"
cargo build -q --release --manifest-path "$manifest" 2>/dev/null
target_dir="$("$real_cargo" metadata --no-deps --format-version 1 --manifest-path "$manifest" \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
poet_filter_bin="$target_dir/release/poet-filter"

shim="$(mktemp -d)"
trap 'rm -rf "$shim"' EXIT
cat > "$shim/cargo" <<EOF
#!/bin/bash
set -o pipefail
"$real_cargo" "\$@" 2>&1 | "$poet_filter_bin" filter --command "cargo \$1"
EOF
chmod +x "$shim/cargo"

# Writes the fixture of one task into the current folder: a crate whose test fails on one bug.
write_task() {
  cat > Cargo.toml <<'EOF'
[package]
name = "fx"
version = "0.1.0"
edition = "2021"
EOF
  mkdir -p src
  case "$1" in
    sum) cat > src/lib.rs <<'EOF'
pub fn sum_to(n: u32) -> u32 { (1..n).sum() }
#[cfg(test)] mod tests { use super::*;
  #[test] fn sums() { assert_eq!(sum_to(4), 10); }
  #[test] fn zero() { assert_eq!(sum_to(0), 0); } }
EOF
    ;;
    even) cat > src/lib.rs <<'EOF'
pub fn is_even(x: u32) -> bool { x % 2 == 1 }
#[cfg(test)] mod tests { use super::*;
  #[test] fn four_is_even() { assert!(is_even(4)); }
  #[test] fn three_is_odd() { assert!(!is_even(3)); } }
EOF
    ;;
    max) cat > src/lib.rs <<'EOF'
pub fn max3(a: i32, b: i32, c: i32) -> i32 { if a > b { a } else { b } }
#[cfg(test)] mod tests { use super::*;
  #[test] fn picks_the_largest() { assert_eq!(max3(1, 9, 4), 9); }
  #[test] fn third_can_win() { assert_eq!(max3(1, 2, 7), 7); } }
EOF
    ;;
    words) cat > src/lib.rs <<'EOF'
pub fn second_word(s: &str) -> &str { s.split_whitespace().next().unwrap_or("") }
#[cfg(test)] mod tests { use super::*;
  #[test] fn second() { assert_eq!(second_word("alpha beta gamma"), "beta"); }
  #[test] fn missing() { assert_eq!(second_word("alpha"), ""); } }
EOF
    ;;
    temp) cat > src/lib.rs <<'EOF'
pub fn to_celsius(f: i32) -> i32 { (f - 30) * 5 / 9 }
#[cfg(test)] mod tests { use super::*;
  #[test] fn freezing() { assert_eq!(to_celsius(32), 0); }
  #[test] fn boiling() { assert_eq!(to_celsius(212), 100); } }
EOF
    ;;
    fib) cat > src/lib.rs <<'EOF'
pub fn fib(n: u32) -> u64 { if n < 2 { n as u64 } else { fib(n - 1) + fib(n - 2) + 1 } }
#[cfg(test)] mod tests { use super::*;
  #[test] fn first_values() { assert_eq!(fib(0), 0); assert_eq!(fib(1), 1); }
  #[test] fn tenth() { assert_eq!(fib(10), 55); } }
EOF
    ;;
  esac
}

tasks="sum even max words temp fib"
for task in $tasks; do
  work="$(mktemp -d)"
  (
    cd "$work" || exit 1
    write_task "$task"
    prompt="The tests in this crate fail. Fix the bug in src/lib.rs so that cargo test passes. Do not change the tests. Check with cargo test."
    if [ "$arm" = condensed ]; then
      export PATH="$shim:$PATH"
    fi
    claude -p "$prompt" --model "$model" --max-budget-usd "$budget" \
      --permission-mode acceptEdits \
      --allowedTools "Bash(cargo:*)" Read Edit Write \
      --output-format json > session.json 2> session.err
    cost="$(python3 -c 'import json; print(json.load(open("session.json")).get("total_cost_usd", 0))' 2>/dev/null || echo 0)"
    if "$real_cargo" test -q >/dev/null 2>&1; then passed=true; else passed=false; fi
    python3 - "$task" "$arm" "$passed" "$cost" <<'PY'
import json, platform, sys
task, arm, passed, cost = sys.argv[1], sys.argv[2], sys.argv[3] == "true", float(sys.argv[4])
print(json.dumps({
    "measurement": "poet-filter-task-success",
    "group": arm,
    "conditions": {"task": task, "arch": platform.machine(), "os": platform.system().lower()},
    "observations": [
        {"kind": "flag", "name": "task_passed", "value": passed},
        {"kind": "number", "name": "cost_usd", "unit": "usd", "value": cost, "better": "lower"},
    ],
}))
PY
  )
  rm -rf "$work"
done
