#[path = "support/doctor_aggregate.rs"]
mod aggregate_support;
mod support;

type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

#[test]
fn healthy_agent_report_is_compact_deterministic_and_read_only() -> TestResult {
    let fixture = aggregate_support::configured_fixture()?;
    let before = fixture.snapshot()?;
    let arguments = ["doctor", "manifest", "--format", "agent"];
    let output = fixture.command(arguments)?;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout.clone())?,
        "summary clean: 0 error, 0 drift, 0 warning, 0 unsupported, 1 healthy\n"
    );
    assert!(output.stderr.is_empty());
    assert_eq!(fixture.command(arguments)?.stdout, output.stdout);
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn agent_findings_match_json_for_aggregate_resource_and_scope_filters() -> TestResult {
    let fixture = aggregate_support::configured_fixture()?;
    fixture.write_home(".claude/settings.json", "malformed")?;
    std::fs::remove_file(fixture.home().join(".claude/CLAUDE.md"))?;
    fixture.write_repository(
        "harness/skills/alpha/SKILL.md",
        "# Alpha\n[missing](absent.md)\n",
    )?;
    let before = fixture.snapshot()?;
    let selections = std::iter::once(vec!["doctor"])
        .chain(aggregate_support::ORDER.map(|resource| vec!["doctor", resource]))
        .chain([
            vec!["doctor", "--agent", "claude", "--scope", "user"],
            vec![
                "doctor", "skills", "--agent", "cursor", "--scope", "project",
            ],
            vec!["doctor", "skills", "--path", "harness/skills", "--local"],
        ]);
    for selection in selections {
        let structured = fixture.command(selection.iter().copied().chain(["--format", "json"]))?;
        let agent = fixture.command(selection.iter().copied().chain(["--format", "agent"]))?;
        assert_eq!(
            agent.status.code(),
            structured.status.code(),
            "{selection:?}"
        );
        assert!(agent.stderr.is_empty());
        let output = String::from_utf8(agent.stdout)?;
        let diagnostics: Vec<serde_json::Value> = serde_json::from_slice(&structured.stdout)?;
        let findings = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic["state"] != "healthy")
            .collect::<Vec<_>>();
        let mut lines = output.lines().collect::<Vec<_>>();
        assert!(
            lines
                .pop()
                .is_some_and(|summary| summary.starts_with("summary "))
        );
        assert_eq!(lines.len(), findings.len(), "{selection:?}: {output}");
        assert!(lines.windows(2).all(|pair| pair.first() <= pair.get(1)));
        for finding in findings {
            let state = finding["state"].as_str().ok_or("missing state")?;
            let resource = finding["resource"].as_str().ok_or("missing resource")?;
            let message = finding["measurement"]
                .as_str()
                .or_else(|| finding["message"].as_str())
                .ok_or("missing message")?;
            let position = lines
                .iter()
                .position(|line| {
                    line.starts_with(&format!("{state} {resource}")) && line.contains(message)
                })
                .ok_or_else(|| format!("missing {finding}: {output}"))?;
            let line = lines.remove(position);
            if let Some(file) = finding["file"].as_str() {
                let number = finding["line"].as_u64().ok_or("missing line")?;
                assert!(line.contains(&format!("{file}:{number}")), "{line}");
                if selection.contains(&"claude") && resource == "skills" {
                    assert!(line.contains("claude:user"), "{line}");
                }
            }
        }
    }
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn agent_format_is_exposed_and_ignores_human_render_options() -> TestResult {
    let fixture = aggregate_support::configured_fixture()?;
    let help = fixture.command(["doctor", "--help"])?;
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8(help.stdout)?.contains("- agent: Compact plain-text findings"));
    let output = fixture.command([
        "doctor",
        "manifest",
        "--format",
        "agent",
        "--color",
        "always",
        "--verbose",
    ])?;
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        output.stdout,
        fixture
            .command(["doctor", "manifest", "--format", "agent"])?
            .stdout
    );
    assert!(output.stderr.is_empty());
    Ok(())
}

#[test]
fn agent_warning_retains_location_and_zero_exit_code() -> TestResult {
    let fixture = aggregate_support::configured_fixture()?;
    fixture.write_repository("harness/skills/alpha/SKILL.md", &"word ".repeat(4400))?;
    let output = fixture.command([
        "doctor",
        "skills",
        "--path",
        "harness/skills",
        "--format",
        "agent",
    ])?;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let output = String::from_utf8(output.stdout)?;
    assert!(output.starts_with("warning skills: harness/skills/alpha/SKILL.md:1 budget "));
    assert!(output.contains("o200k_base\nsummary findings:"));
    Ok(())
}
