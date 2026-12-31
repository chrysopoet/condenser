//! The documentation rules, checked on every test run: the main README is short and links every
//! component's README, every component has one, and the command example of the main README is run
//! for real.

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::{Command, Stdio};

/// The most lines the main README may have, as the README-shape decision sets it.
const MAX_MAIN_README_LINES: usize = 100;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main_readme() -> String {
    fs::read_to_string(repository().join("README.md")).expect("the main README")
}

/// The body of the first fenced block of `language` under the heading "### Use". The example is a
/// shell script, so it runs only where `sh` does.
#[cfg(unix)]
fn use_block(language: &str) -> String {
    let readme = main_readme();
    let after_heading = readme.split("### Use").nth(1).expect("a 'Use' heading");
    after_heading
        .split(&format!("```{language}\n"))
        .nth(1)
        .unwrap_or_else(|| panic!("a {language} block under the heading"))
        .split("\n```")
        .next()
        .expect("the end of the block")
        .to_string()
}

#[test]
fn the_main_readme_is_short() {
    let lines = main_readme().lines().count();
    assert!(
        lines <= MAX_MAIN_README_LINES,
        "the main README has {lines} lines; move detail to the README of the component that owns it"
    );
}

#[test]
fn every_component_has_a_readme_that_the_main_readme_links() {
    let main = main_readme();
    let mut names: Vec<String> = fs::read_dir(repository().join("crates"))
        .expect("read crates/")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("Cargo.toml").exists())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 4, "found {names:?}");
    for name in names {
        let readme = repository().join("crates").join(&name).join("README.md");
        let text = fs::read_to_string(&readme)
            .unwrap_or_else(|_| panic!("component {name} has no README.md"));
        assert!(
            text.trim().len() > 100,
            "the README of {name} is hardly written"
        );
        assert!(
            main.contains(&format!("(crates/{name}/README.md)")),
            "the main README does not link the README of {name}"
        );
    }
}

/// The command example of the README runs in a scratch folder, and keeps the failure it shows.
#[cfg(unix)]
#[test]
fn the_command_example_of_the_main_readme_runs() {
    let scratch = std::env::temp_dir().join(format!("poet-filter-readme-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).unwrap();

    // `poet-filter` is on the PATH, as the README's Install makes it.
    let binary = Path::new(env!("CARGO_BIN_EXE_poet-filter"));
    let path = format!(
        "{}:{}",
        binary.parent().unwrap().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = Command::new("sh")
        .args(["-ec", &use_block("sh")])
        .current_dir(&scratch)
        .env("PATH", &path)
        .env_remove("POET_FILTER_BUDGET")
        .env_remove("CONDENSER_BUDGET")
        .stdin(Stdio::null())
        .output()
        .expect("run sh");
    let shown = String::from_utf8_lossy(&output.stdout).into_owned();
    let _ = fs::remove_dir_all(&scratch);
    assert!(
        output.status.success(),
        "the example failed:\n{shown}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(shown.contains("lines dropped"), "{shown}");
    assert!(shown.contains("error: step 300 failed"), "{shown}");
}
