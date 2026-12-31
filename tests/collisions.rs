mod run;

use std::fs;
use std::path::Path;

use predicates::prelude::*;
use run::renamer;

fn setup_undo_env(cmd: &mut assert_cmd::Command, undo_dir: &Path) {
    cmd.env("TMPDIR", undo_dir);
    cmd.env("TMP", undo_dir);
    cmd.env("TEMP", undo_dir);
}

fn run_renamer_in_dir(
    dir: &Path,
    undo_dir: &Path,
    inputs: &[&str],
    outputs: &[&str],
    extra_args: &[&str],
) -> anyhow::Result<assert_cmd::assert::Assert> {
    let input_file = undo_dir.join("editor-input");
    let output_file = undo_dir.join("editor-output");
    fs::write(&output_file, outputs.join("\n"))?;

    let mut cmd = renamer("env-editor.py")?;
    setup_undo_env(&mut cmd, undo_dir);
    cmd.args(extra_args)
        .env("TEST_EDITOR_INPUT", &input_file)
        .env("TEST_EDITOR_OUTPUT", &output_file)
        .current_dir(dir)
        .write_stdin(inputs.join("\n"));

    Ok(cmd.assert())
}

fn run_undo_in_dir(dir: &Path, undo_dir: &Path) -> anyhow::Result<assert_cmd::assert::Assert> {
    let mut cmd = assert_cmd::Command::cargo_bin("renamer")?;
    setup_undo_env(&mut cmd, undo_dir);
    cmd.arg("--undo").current_dir(dir);
    Ok(cmd.assert())
}

fn list_entries(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut names: Vec<String> = fs::read_dir(dir)?
        .map(|entry| entry.unwrap().file_name().to_str().unwrap().to_string())
        .collect();
    names.sort();
    Ok(names)
}

#[test]
fn test_issue_75_chained_rename_abc_first() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("ABC"), "alpha")?;
    fs::write(dir.path().join("BCD"), "beta")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["ABC", "BCD"],
        &["ABC1", "ABC"],
        &[],
    )?
    .success()
    .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["ABC", "ABC1"]);
    assert_eq!(fs::read_to_string(dir.path().join("ABC1"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("ABC"))?, "beta");

    Ok(())
}

#[test]
fn test_issue_75_chained_rename_bcd_first() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("ABC"), "alpha")?;
    fs::write(dir.path().join("BCD"), "beta")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["BCD", "ABC"],
        &["ABC", "ABC1"],
        &[],
    )?
    .success()
    .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["ABC", "ABC1"]);
    assert_eq!(fs::read_to_string(dir.path().join("ABC1"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("ABC"))?, "beta");

    Ok(())
}

#[test]
fn test_longer_chain_execution_order() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("1"), "one")?;
    fs::write(dir.path().join("2"), "two")?;
    fs::write(dir.path().join("3"), "three")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["1", "2", "3"],
        &["2", "3", "4"],
        &[],
    )?
    .success()
    .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["2", "3", "4"]);
    assert_eq!(fs::read_to_string(dir.path().join("2"))?, "one");
    assert_eq!(fs::read_to_string(dir.path().join("3"))?, "two");
    assert_eq!(fs::read_to_string(dir.path().join("4"))?, "three");

    Ok(())
}

#[test]
fn test_swap_two_files_cycle() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("A"), "alpha")?;
    fs::write(dir.path().join("B"), "beta")?;

    run_renamer_in_dir(dir.path(), undo_dir.path(), &["A", "B"], &["B", "A"], &[])?
        .success()
        .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["A", "B"]);
    assert_eq!(fs::read_to_string(dir.path().join("A"))?, "beta");
    assert_eq!(fs::read_to_string(dir.path().join("B"))?, "alpha");

    Ok(())
}

#[test]
fn test_rotate_three_files_cycle() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("A"), "alpha")?;
    fs::write(dir.path().join("B"), "beta")?;
    fs::write(dir.path().join("C"), "gamma")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["A", "B", "C"],
        &["B", "C", "A"],
        &[],
    )?
    .success()
    .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["A", "B", "C"]);
    assert_eq!(fs::read_to_string(dir.path().join("B"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("C"))?, "beta");
    assert_eq!(fs::read_to_string(dir.path().join("A"))?, "gamma");

    Ok(())
}

#[test]
fn test_conflict_prints_all_replacements_and_only_real_overwrites() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("1"), "one")?;
    fs::write(dir.path().join("2"), "two")?;
    fs::write(dir.path().join("3"), "existing")?;
    fs::write(dir.path().join("x"), "ex")?;

    let assert = run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["1", "2", "x"],
        &["2", "3", "y"],
        &[],
    )?
    .failure()
    .stderr("Error: Refusing to overwrite existing files.\n")
    .stdout(predicate::str::contains(
        "The following replacements were found:",
    ))
    .stdout(predicate::str::contains("1 -> 2"))
    .stdout(predicate::str::contains("2 -> 3"))
    .stdout(predicate::str::contains("x -> y"))
    .stdout(predicate::str::contains(
        "The following replacements overwrite existing files:",
    ));

    // Parse the overwrite section and assert only `2 -> 3` is listed as overwriting.
    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    let (_, overwrite_section) = stdout
        .split_once("The following replacements overwrite existing files:")
        .expect("missing overwrite section");
    assert!(
        overwrite_section.contains("2 -> 3"),
        "expected 2 -> 3 in overwrite section:\n{}",
        overwrite_section
    );
    assert!(
        !overwrite_section.contains("1 -> 2"),
        "did not expect 1 -> 2 in overwrite section:\n{}",
        overwrite_section
    );
    assert!(
        !overwrite_section.contains("x -> y"),
        "did not expect x -> y in overwrite section:\n{}",
        overwrite_section
    );

    // Nothing on disk should have changed.
    assert_eq!(list_entries(dir.path())?, vec!["1", "2", "3", "x"]);
    assert_eq!(fs::read_to_string(dir.path().join("1"))?, "one");
    assert_eq!(fs::read_to_string(dir.path().join("2"))?, "two");
    assert_eq!(fs::read_to_string(dir.path().join("3"))?, "existing");
    assert_eq!(fs::read_to_string(dir.path().join("x"))?, "ex");

    Ok(())
}

#[test]
fn test_force_chained_overwrite_preserves_intermediate_file() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("1"), "one")?;
    fs::write(dir.path().join("2"), "two")?;
    fs::write(dir.path().join("3"), "existing")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["1", "2"],
        &["2", "3"],
        &["--force"],
    )?
    .success()
    .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["2", "3"]);
    assert_eq!(fs::read_to_string(dir.path().join("2"))?, "one");
    assert_eq!(fs::read_to_string(dir.path().join("3"))?, "two");

    Ok(())
}

#[test]
fn test_undo_chained_rename() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("ABC"), "alpha")?;
    fs::write(dir.path().join("BCD"), "beta")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["ABC", "BCD"],
        &["ABC1", "ABC"],
        &[],
    )?
    .success()
    .stderr("");

    assert_eq!(fs::read_to_string(dir.path().join("ABC1"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("ABC"))?, "beta");

    run_undo_in_dir(dir.path(), undo_dir.path())?
        .success()
        .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["ABC", "BCD"]);
    assert_eq!(fs::read_to_string(dir.path().join("ABC"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("BCD"))?, "beta");

    Ok(())
}

#[test]
fn test_undo_cycle_rename() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("A"), "alpha")?;
    fs::write(dir.path().join("B"), "beta")?;
    fs::write(dir.path().join("C"), "gamma")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["A", "B", "C"],
        &["B", "C", "A"],
        &[],
    )?
    .success()
    .stderr("");

    run_undo_in_dir(dir.path(), undo_dir.path())?
        .success()
        .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["A", "B", "C"]);
    assert_eq!(fs::read_to_string(dir.path().join("A"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("B"))?, "beta");
    assert_eq!(fs::read_to_string(dir.path().join("C"))?, "gamma");

    Ok(())
}

#[test]
fn test_undo_with_unordered_backup_file() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("ABC1"), "alpha")?;
    fs::write(dir.path().join("ABC"), "beta")?;

    let backup = serde_json::json!([
        {
            "original": dir.path().join("ABC1"),
            "new": dir.path().join("ABC")
        },
        {
            "original": dir.path().join("ABC"),
            "new": dir.path().join("BCD")
        }
    ]);
    fs::write(
        undo_dir.path().join("pipe-renamer_undo.json"),
        serde_json::to_string(&backup)?,
    )?;

    run_undo_in_dir(dir.path(), undo_dir.path())?
        .success()
        .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["ABC", "BCD"]);
    assert_eq!(fs::read_to_string(dir.path().join("ABC"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("BCD"))?, "beta");

    Ok(())
}

#[test]
fn test_dot_slash_normalized_chain() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("ABC"), "alpha")?;
    fs::write(dir.path().join("BCD"), "beta")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["ABC", "BCD"],
        &["./ABC1", "./ABC"],
        &[],
    )?
    .success()
    .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["ABC", "ABC1"]);
    assert_eq!(fs::read_to_string(dir.path().join("ABC1"))?, "alpha");
    assert_eq!(fs::read_to_string(dir.path().join("ABC"))?, "beta");

    Ok(())
}

#[test]
fn test_dot_slash_self_rename_noop() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("A"), "alpha")?;

    run_renamer_in_dir(dir.path(), undo_dir.path(), &["A"], &["./A"], &[])?
        .success()
        .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["A"]);
    assert_eq!(fs::read_to_string(dir.path().join("A"))?, "alpha");

    Ok(())
}

#[cfg(unix)]
#[test]
fn test_broken_symlink_conflict_detected() -> anyhow::Result<()> {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("A"), "alpha")?;
    symlink(dir.path().join("does-not-exist"), dir.path().join("B"))?;

    run_renamer_in_dir(dir.path(), undo_dir.path(), &["A"], &["B"], &[])?
        .failure()
        .stderr("Error: Refusing to overwrite existing files.\n");

    Ok(())
}

#[cfg(unix)]
#[test]
fn test_custom_rename_command_chain_and_cycle() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let undo_dir = tempfile::tempdir()?;
    fs::write(dir.path().join("A"), "alpha")?;
    fs::write(dir.path().join("B"), "beta")?;
    fs::write(dir.path().join("1"), "one")?;
    fs::write(dir.path().join("2"), "two")?;

    run_renamer_in_dir(
        dir.path(),
        undo_dir.path(),
        &["1", "2", "A", "B"],
        &["2", "3", "B", "A"],
        &["--rename-command", "mv"],
    )?
    .success()
    .stderr("");

    assert_eq!(list_entries(dir.path())?, vec!["2", "3", "A", "B"]);
    assert_eq!(fs::read_to_string(dir.path().join("2"))?, "one");
    assert_eq!(fs::read_to_string(dir.path().join("3"))?, "two");
    assert_eq!(fs::read_to_string(dir.path().join("A"))?, "beta");
    assert_eq!(fs::read_to_string(dir.path().join("B"))?, "alpha");

    Ok(())
}
