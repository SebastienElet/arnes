#![cfg(test)]
#[path = "support/skills.rs"]
pub mod skill_support;
pub mod support;

use arnes::Roots;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;
use support::Fixture;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[test]
fn repository_and_home_roots_are_injectable() {
    let roots = Roots::new("fixture/repository", "fixture/home");
    assert_eq!(roots.repository(), Path::new("fixture/repository"));
    assert_eq!(roots.home(), Path::new("fixture/home"));
}

fn checkout_fixture() -> TestResult<Fixture> {
    let fixture = skill_support::configured_fixture()?;
    fixture.write_repository("home/.arnes.yaml", skill_support::MANIFEST)?;
    fs::remove_file(fixture.home().join(".arnes.yaml"))?;
    symlink(
        "../repository/home/.arnes.yaml",
        fixture.home().join(".arnes.yaml"),
    )?;
    let output = Command::new("git")
        .args(["-c", "init.templateDir=", "init", "--quiet"])
        .current_dir(fixture.repository())
        .env_clear()
        .env("HOME", fixture.home())
        .env("PATH", "/usr/bin:/bin")
        .output()?;
    assert!(output.status.success(), "{output:?}");
    Ok(fixture)
}

fn doctor(fixture: &Fixture, directory: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_arnes"));
    command
        .arg("doctor")
        .current_dir(directory)
        .env_clear()
        .env("HOME", fixture.home())
        .env("PATH", fixture.home().join("bin"));
    command
}

#[test]
fn doctor_rejects_an_implicit_source_root_that_differs_from_the_current_directory() -> TestResult {
    let fixture = checkout_fixture()?;
    let before = fixture.snapshot()?;
    for format in ["json", "human", "agent"] {
        let args = ["skills", "--agent", "codex", "--format", format];
        let expected = doctor(&fixture, fixture.repository()).args(args).output()?;
        assert_eq!(expected.status.code(), Some(0), "{expected:?}");
        let explicit = doctor(&fixture, fixture.repository())
            .args(args)
            .env("ARNES_REPOSITORY_ROOT", fixture.repository())
            .output()?;
        assert_eq!(expected.stdout, explicit.stdout);
        for directory in [
            fixture.home(),
            fixture.repository().join("harness").as_path(),
        ] {
            let actual = doctor(&fixture, directory).args(args).output()?;
            assert_eq!(actual.status.code(), Some(2), "{actual:?}");
            let stdout = String::from_utf8(actual.stdout)?;
            assert!(stdout.contains("found checkout"), "{stdout}");
            assert!(stdout.contains(&fixture.repository().canonicalize()?.display().to_string()));
            assert!(stdout.contains("ARNES_REPOSITORY_ROOT"));
            assert!(stdout.contains("ARNES_SOURCE_ROOT"));
            assert!(!stdout.contains("broken"), "{stdout}");
            assert_eq!(actual.stderr, expected.stderr);
        }
    }
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn doctor_rejects_an_unknown_source_root_before_diagnosing_resources() -> TestResult {
    let fixture = skill_support::configured_fixture()?;
    fs::create_dir(fixture.repository().join(".git"))?;
    let before = fixture.snapshot()?;
    for selector in [vec![], vec!["skills"]] {
        for format in ["json", "human", "agent"] {
            let output = doctor(&fixture, fixture.repository())
                .args(&selector)
                .args(["--format", format])
                .output()?;
            assert_eq!(output.status.code(), Some(2), "{output:?}");
            assert!(output.stderr.is_empty());
            let stdout = String::from_utf8(output.stdout)?;
            assert!(
                stdout.contains("could not determine the source root"),
                "{stdout}"
            );
            assert!(stdout.contains(&fixture.home().join(".arnes.yaml").display().to_string()));
            assert!(stdout.contains("no .git directory or file in ancestors of"));
            assert!(stdout.contains("ARNES_REPOSITORY_ROOT"));
            assert!(stdout.contains("ARNES_SOURCE_ROOT"));
            assert!(!stdout.contains("broken"), "{stdout}");
            if format == "json" {
                let diagnostics: Vec<serde_json::Value> = serde_json::from_str(&stdout)?;
                assert_eq!(diagnostics.len(), 1);
                let diagnostic = diagnostics.first().ok_or("missing root diagnostic")?;
                assert_eq!(diagnostic["state"], "error");
            }
        }
    }
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn explicit_repository_root_works_outside_a_checkout() -> TestResult {
    let fixture = skill_support::configured_fixture()?;
    let before = fixture.snapshot()?;
    let output = doctor(&fixture, fixture.home())
        .args(["skills", "--agent", "codex", "--format", "json"])
        .env("ARNES_REPOSITORY_ROOT", fixture.repository())
        .output()?;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        output.stdout,
        fixture
            .command(["doctor", "skills", "--agent", "codex", "--format", "json"])?
            .stdout
    );
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn explicit_source_root_overrides_repository_sources_without_checkout_discovery() -> TestResult {
    let fixture = skill_support::configured_fixture()?;
    let before = fixture.snapshot()?;
    for repository in [None, Some(fixture.home())] {
        let mut command = doctor(&fixture, fixture.home());
        command
            .args(["skills", "--agent", "codex", "--format", "json"])
            .env("ARNES_SOURCE_ROOT", fixture.repository());
        if let Some(repository) = repository {
            command.env("ARNES_REPOSITORY_ROOT", repository);
        }
        let output = command.output()?;
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(
            output.stdout,
            fixture
                .command(["doctor", "skills", "--agent", "codex", "--format", "json"])?
                .stdout
        );
    }
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn doctor_discovers_the_checkout_of_an_explicit_manifest() -> TestResult {
    let fixture = checkout_fixture()?;
    let expected = doctor(&fixture, fixture.repository())
        .args(["skills", "--agent", "codex", "--format", "json"])
        .output()?;
    fixture.write_repository("config/custom.yaml", skill_support::MANIFEST)?;
    fs::remove_file(fixture.repository().join("home/.arnes.yaml"))?;
    let before = fixture.snapshot()?;
    let output = doctor(&fixture, fixture.repository())
        .args(["skills", "--agent", "codex", "--format", "json"])
        .env(
            "ARNES_MANIFEST",
            fixture.repository().join("config/custom.yaml"),
        )
        .output()?;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, expected.stdout);
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn invalid_explicit_roots_are_not_replaced_by_discovery() -> TestResult {
    let fixture = checkout_fixture()?;
    for name in ["ARNES_REPOSITORY_ROOT", "ARNES_SOURCE_ROOT"] {
        for value in [
            Path::new(""),
            Path::new("relative"),
            fixture.repository().join("missing").as_path(),
            fixture.repository().join("home/.arnes.yaml").as_path(),
        ] {
            let output = doctor(&fixture, fixture.home())
                .args(["skills", "--format", "json"])
                .env(name, value)
                .output()?;
            assert_eq!(output.status.code(), Some(2), "{output:?}");
            let stdout = String::from_utf8(output.stdout)?;
            assert!(
                stdout.contains(&format!("{name} must be an existing absolute directory")),
                "{stdout}"
            );
        }
    }
    Ok(())
}

#[test]
fn unresolved_manifest_symlinks_report_the_search_location_and_root_override() -> TestResult {
    let fixture = checkout_fixture()?;
    fs::remove_file(fixture.repository().join("home/.arnes.yaml"))?;
    let before = fixture.snapshot()?;
    let output = doctor(&fixture, fixture.home())
        .args(["--format", "json"])
        .output()?;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("could not determine the source root"));
    assert!(stdout.contains(&fixture.home().join(".arnes.yaml").display().to_string()));
    assert!(stdout.contains("ARNES_REPOSITORY_ROOT"));
    assert!(!stdout.contains("broken"));
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn checkout_discovery_accepts_git_files_without_running_git() -> TestResult {
    let fixture = checkout_fixture()?;
    let metadata = fixture.home().join("git-metadata");
    let output = Command::new("git")
        .args([
            "-c",
            "init.templateDir=",
            "init",
            "--quiet",
            "--separate-git-dir",
        ])
        .arg(&metadata)
        .current_dir(fixture.repository())
        .env_clear()
        .env("HOME", fixture.home())
        .env("PATH", "/usr/bin:/bin")
        .output()?;
    assert!(output.status.success(), "{output:?}");
    assert!(fixture.repository().join(".git").is_file());
    let before = fixture.snapshot()?;
    let output = doctor(&fixture, fixture.repository())
        .args(["skills", "--agent", "codex", "--format", "json"])
        .output()?;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn checkout_discovery_rejects_symbolic_git_markers() -> TestResult {
    let fixture = checkout_fixture()?;
    fs::rename(
        fixture.repository().join(".git"),
        fixture.home().join("git-metadata"),
    )?;
    symlink(
        fixture.home().join("git-metadata"),
        fixture.repository().join(".git"),
    )?;
    let before = fixture.snapshot()?;
    let output = doctor(&fixture, fixture.home())
        .args(["skills", "--format", "json"])
        .output()?;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("is not a Git directory or file"));
    assert!(stdout.contains(&fixture.repository().join(".git").display().to_string()));
    assert!(stdout.contains("ARNES_REPOSITORY_ROOT"));
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn checkout_discovery_never_reports_another_projects_resources_as_healthy() -> TestResult {
    let fixture = checkout_fixture()?;
    fixture.write_repository(".agents/skills/beta/references/missing.md", "present\n")?;
    let project = fixture.home().join("other-project");
    fs::create_dir(&project)?;
    let output = doctor(&fixture, &project)
        .args([
            "skills", "--agent", "codex", "--scope", "project", "--format", "json",
        ])
        .output()?;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("ARNES_REPOSITORY_ROOT"), "{stdout}");
    assert!(!stdout.contains("healthy"), "{stdout}");
    Ok(())
}
