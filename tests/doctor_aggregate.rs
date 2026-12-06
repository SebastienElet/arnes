#![cfg(test)]
#[path = "support/doctor_aggregate.rs"]
mod aggregate_support;
mod support;
use aggregate_support::{ORDER, configured_fixture, set_mode};
use serde_json::Value;
use std::fs;
#[test]
fn aggregate_shows_score_beside_verdict() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    let before = fixture.snapshot()?;
    let output = fixture.command(["doctor"])?;
    let human = String::from_utf8(output.stdout)?;
    assert!(human.contains("Verdict: HEALTHY · Score: 100/100 [##########] · 10 conforming / 10 applicable controls"), "{human}");
    assert_eq!(human.matches("Verdict:").count(), 1, "{human}");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}

#[test]
fn multiple_skill_findings_keep_the_same_weight_and_do_not_hide_drift()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    for contents in [
        "# Alpha\n[one](references/one.md)\n",
        "# Alpha\n[one](references/one.md)\n[two](references/two.md)\n",
    ] {
        fixture.write_repository("harness/skills/alpha/SKILL.md", contents)?;
        let output = fixture.command(["doctor"])?;
        let human = String::from_utf8(output.stdout)?;
        assert!(human.contains("Verdict: DRIFT DETECTED · Score: 90/100 [#########-] · 9 conforming / 10 applicable controls"), "{human}");
        assert!(human.contains("references/one.md"), "{human}");
        if contents.contains("two.md") {
            assert!(human.contains("references/two.md"), "{human}");
        }
        assert_eq!(output.status.code(), Some(1));
    }
    Ok(())
}

#[test]
fn warning_reduces_score_without_changing_exit_status()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    fixture.write_repository("harness/skills/alpha/SKILL.md", &" a".repeat(4000))?;
    let output = fixture.command(["doctor"])?;
    let human = String::from_utf8(output.stdout)?;
    assert!(
        human.contains("Verdict: WARNINGS · Score: 90/100"),
        "{human}"
    );
    assert!(human.contains("4000/5000"), "{human}");
    assert_eq!(output.status.code(), Some(0));
    Ok(())
}

#[test]
fn filtered_unsupported_controls_and_errors_explain_unavailable_score()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    let output = fixture.command([
        "doctor",
        "instructions",
        "--agent",
        "claude",
        "--scope",
        "project",
    ])?;
    let human = String::from_utf8(output.stdout)?;
    assert!(
        human.contains(
            "Score: unavailable (no applicable controls) · 0 conforming / 0 applicable controls"
        ),
        "{human}"
    );
    assert!(
        human.contains("Unsupported controls: 1 (excluded)"),
        "{human}"
    );
    assert!(
        human.contains("Scope: instructions · claude agent · project scope"),
        "{human}"
    );
    assert_eq!(output.status.code(), Some(0));

    fixture.write_home(".arnes.yaml", "version: [invalid\n")?;
    let output = fixture.command(["doctor"])?;
    let human = String::from_utf8(output.stdout)?;
    assert!(
        human.contains(
            "Verdict: INCOMPLETE · Score: unavailable (incomplete verification: error diagnostics)"
        ),
        "{human}"
    );
    assert!(human.contains("error manifest:"), "{human}");
    assert_eq!(output.status.code(), Some(2));
    Ok(())
}

fn json(
    output: &std::process::Output,
) -> Result<Vec<Value>, Box<dyn std::error::Error + Send + Sync>> {
    Ok(serde_json::from_slice(&output.stdout)?)
}
#[test]
fn healthy_aggregate_is_deterministic_ordered_and_read_only()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    let before = fixture.snapshot()?;
    let human = fixture.command(["doctor", "-v"])?;
    assert_eq!(fixture.snapshot()?, before);
    let repeated_human = fixture.command(["doctor", "-v"])?;
    assert_eq!(fixture.snapshot()?, before);
    let structured = fixture.command(["doctor", "--format", "json"])?;
    assert_eq!(fixture.snapshot()?, before);
    let repeated_structured = fixture.command(["doctor", "--format", "json"])?;
    assert_eq!(
        human.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&human.stdout)
    );
    assert_eq!(human.stdout, repeated_human.stdout);
    assert_eq!(structured.status.code(), Some(0));
    assert_eq!(structured.stdout, repeated_structured.stdout);
    assert_eq!(fixture.snapshot()?, before);
    let human = String::from_utf8(human.stdout)?;
    assert!(
        human.starts_with("Doctor\nVerdict: HEALTHY · Score: 100/100 "),
        "{human}"
    );
    let positions = [
        "Manifest\n",
        "\n\nConfig · user scope\n",
        "\n\nInstructions · user scope\n",
        "\n\nSkills · user scope · 1 agent\n",
        "\n\nPrompts · user scope\n",
        "\n\nCommands · user scope\n",
        "\n\nRules · user scope\n",
        "\n\nHooks · user scope\n",
        "\n\nMCP\n",
        "\n\nStatusline\n",
    ]
    .map(
        |heading| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
            Ok({
                human
                    .find(heading)
                    .ok_or_else(|| format!("missing {heading:?}: {human}"))?
            })
        },
    )
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    assert!(
        positions
            .windows(2)
            .map(
                |pair| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
                    Ok({
                        *(pair).first().ok_or("missing fixture index 0")?
                            < *(pair).get(1).ok_or("missing fixture index 1")?
                    })
                }
            )
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .all(std::convert::identity)
    );
    let diagnostics = json(&structured)?;
    for resource in ORDER {
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.get("resource").and_then(Value::as_str) == Some(resource)
                    && diagnostic.get("state").and_then(Value::as_str) == Some("healthy")
            }),
            "missing healthy {resource} diagnostic"
        );
    }
    let groups = diagnostics.iter().try_fold(
        Vec::new(),
        |mut groups, diagnostic| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
            Ok({
                let resource = (*(diagnostic)
                    .get("resource")
                    .ok_or("missing fixture index resource")?)
                .as_str()
                .ok_or("expected JSON string")?;
                if groups.last() != Some(&resource) {
                    groups.push(resource);
                }
                groups
            })
        },
    )?;
    assert_eq!(groups, ORDER);
    Ok(())
}
#[test]
fn filtered_aggregate_reuses_each_direct_resource_diagnostic()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    let before = fixture.snapshot()?;
    let _: () = for resource in ORDER {
        let (agent, scope) = match resource {
            "mcp" => ("claude", "project"),
            "statusline" => ("codex", "project"),
            _ => ("claude", "user"),
        };
        let aggregate = fixture.command([
            "doctor", "--agent", agent, "--scope", scope, "--format", "json",
        ])?;
        assert_eq!(fixture.snapshot()?, before);
        let aggregate = json(&aggregate)?;
        let direct = fixture.command([
            "doctor", resource, "--agent", agent, "--scope", scope, "--format", "json",
        ])?;
        assert_eq!(fixture.snapshot()?, before);
        let expected = json(&direct)?;
        let actual = aggregate
            .iter()
            .map(
                |diagnostic| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
                    let include = {
                        *(diagnostic)
                            .get("resource")
                            .ok_or("missing fixture index resource")?
                            == resource
                    };
                    Ok((include, diagnostic))
                },
            )
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|(include, _)| *include)
            .map(|(_, entry)| entry)
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(actual, expected, "{resource}");
    };
    Ok(())
}
#[test]
fn aggregate_surfaces_every_drift_without_mutation()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    fs::remove_file(fixture.home().join(".claude/settings.json"))?;
    fs::remove_file(fixture.home().join(".claude/CLAUDE.md"))?;
    fs::remove_file(fixture.home().join(".claude/skills/alpha"))?;
    fixture.write_home(".claude/commands/deploy.md", "stale\n")?;
    fs::remove_file(fixture.home().join(".claude/rules/aggregate.md"))?;
    fixture.write_repository(
        ".mcp.json",
        r#"{"mcpServers":{"managed":{"command":"other"}}}"#,
    )?;
    fixture.write_repository(
        ".codex/config.toml",
        "[tui]\nstatus_line = [\"current-dir\", \"model\"]\n",
    )?;
    let before = fixture.snapshot()?;
    let output = fixture.command(["doctor", "--format", "json"])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fixture.snapshot()?, before);
    let drifted = json(&output)?
        .into_iter()
        .map(
            |diagnostic| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
                let include = {
                    *(diagnostic)
                        .get("state")
                        .ok_or("missing fixture index state")?
                        == "drift"
                };
                Ok((include, diagnostic))
            },
        )
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|(include, _)| *include)
        .map(|(_, entry)| entry)
        .map(
            |diagnostic| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
                Ok((*(diagnostic)
                    .get("resource")
                    .ok_or("missing fixture index resource")?)
                .as_str()
                .ok_or("expected JSON string")?
                .to_owned())
            },
        )
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        drifted,
        (*(ORDER).get(1..).ok_or("missing fixture index 1..")?)
            .iter()
            .map(|resource| (*resource).to_owned())
            .collect()
    );
    Ok(())
}
#[test]
fn operational_error_does_not_suppress_later_resources()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    let before = fixture.snapshot()?;
    let permissions = fs::metadata(fixture.repository().join("harness/AGENTS.md"))?.permissions();
    set_mode(&fixture.repository().join("harness/AGENTS.md"), 0o000)?;
    let unreadable = fs::metadata(fixture.repository().join("harness/AGENTS.md"))?.permissions();
    let output = fixture.command(["doctor", "--format", "json"])?;
    assert_eq!(
        fs::metadata(fixture.repository().join("harness/AGENTS.md"))?.permissions(),
        unreadable
    );
    fs::set_permissions(fixture.repository().join("harness/AGENTS.md"), permissions)?;
    assert_eq!(fixture.snapshot()?, before);
    assert_eq!(output.status.code(), Some(2));
    let diagnostics = json(&output)?;
    assert!(
        diagnostics
            .iter()
            .map(
                |diagnostic| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
                    Ok({
                        *(diagnostic)
                            .get("resource")
                            .ok_or("missing fixture index resource")?
                            == "instructions"
                            && *(diagnostic)
                                .get("state")
                                .ok_or("missing fixture index state")?
                                == "error"
                    })
                }
            )
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .any(std::convert::identity)
    );
    assert!(
        diagnostics
            .iter()
            .map(
                |diagnostic| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
                    Ok({
                        *(diagnostic)
                            .get("resource")
                            .ok_or("missing fixture index resource")?
                            == "statusline"
                            && *(diagnostic)
                                .get("state")
                                .ok_or("missing fixture index state")?
                                == "healthy"
                    })
                }
            )
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .any(std::convert::identity)
    );
    Ok(())
}

#[test]
fn aggregate_preserves_one_fixture_through_healthy_drift_and_fatal_states()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    for (exit_code, resource, state) in [
        (0, "instructions", "healthy"),
        (1, "instructions", "drift"),
        (2, "manifest", "error"),
    ] {
        let before = fixture.snapshot()?;
        for format in ["human", "json", "agent"] {
            let output = fixture.command(["doctor", "--format", format])?;
            assert_eq!(fixture.snapshot()?, before, "{state}, {format}");
            assert_eq!(output.status.code(), Some(exit_code), "{state}, {format}");
            assert_eq!(output.stderr, [] as [u8; 0]);
            if format == "json" {
                let diagnostics = json(&output)?;
                assert!(diagnostics.iter().any(|diagnostic| {
                    diagnostic.get("resource").and_then(Value::as_str) == Some(resource)
                        && diagnostic.get("state").and_then(Value::as_str) == Some(state)
                }));
            } else if format == "human" {
                let output = String::from_utf8(output.stdout)?;
                let verdict = match exit_code {
                    0 => "HEALTHY",
                    1 => "DRIFT DETECTED",
                    _ => "INCOMPLETE",
                };
                assert!(
                    output.contains(&format!("Verdict: {verdict} · Score: ")),
                    "{output}"
                );
                assert_eq!(output.matches("Verdict:").count(), 1, "{output}");
                if exit_code == 0 {
                    assert!(output.contains("H healthy: 10"), "{output}");
                    assert!(!output.contains("Manifest\n"));
                    assert!(!output.contains("manifest is valid"));
                } else {
                    assert!(output.contains(state), "{output}");
                    assert!(output.contains(resource), "{output}");
                }
            } else {
                assert_ne!(output.stdout, [] as [u8; 0]);
            }
        }
        match exit_code {
            0 => fs::remove_file(fixture.home().join(".claude/CLAUDE.md"))?,
            1 => fixture.write_home(".arnes.yaml", "version: [invalid\n")?,
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn aggregate_filters_cover_summary_graph_and_contextual_findings()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    fs::remove_file(fixture.home().join(".claude/CLAUDE.md"))?;
    let before = fixture.snapshot()?;
    let output = fixture.command([
        "doctor", "--agent", "claude", "--scope", "user", "--color", "never",
    ])?;
    assert_eq!(fixture.snapshot()?, before);
    assert_eq!(output.status.code(), Some(1));
    let output = String::from_utf8(output.stdout)?;
    assert!(
        output.starts_with("Doctor · claude agent · user scope\n"),
        "{output}"
    );
    assert!(output.contains("D drift: 1"), "{output}");
    assert!(output.contains("  instructions\n  D 1"), "{output}");
    assert!(
        output.contains("claude user instructions claude-user-instructions"),
        "{output}"
    );
    assert!(
        output.contains(
            &fixture
                .home()
                .join(".claude/CLAUDE.md")
                .display()
                .to_string()
        ),
        "{output}"
    );
    assert!(!output.contains("codex"), "{output}");
    assert!(!output.contains("cursor"), "{output}");
    assert!(!output.contains("project"), "{output}");
    assert!(!output.contains('\x1b'));
    let verbose = fixture.command(["doctor", "--agent", "claude", "--scope", "user", "-v"])?;
    let verbose = String::from_utf8(verbose.stdout)?;
    assert!(
        verbose.contains("healthy manifest: manifest is valid"),
        "{verbose}"
    );
    assert!(verbose.contains("HEALTHY alpha"), "{verbose}");
    Ok(())
}

#[test]
fn undeclared_cursor_aggregate_is_unsupported_instead_of_healthy()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixture = configured_fixture()?;
    let before = fixture.snapshot()?;
    let output = fixture.command(["doctor", "--agent", "cursor", "--format", "json"])?;
    assert_eq!(fixture.snapshot()?, before);
    assert_eq!(output.status.code(), Some(0));
    let diagnostics = json(&output)?;
    let resources = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.get("resource").and_then(Value::as_str) != Some("manifest"))
        .collect::<Vec<_>>();
    assert_ne!(resources, [] as [&serde_json::Value; 0]);
    assert!(resources.iter().all(|diagnostic| {
        diagnostic.get("state").and_then(Value::as_str) == Some("unsupported")
    }));
    let human = fixture.command(["doctor", "--agent", "cursor"])?;
    assert_eq!(human.status.code(), Some(0));
    let human = String::from_utf8(human.stdout)?;
    assert!(human.contains("Verdict: NO APPLICABLE DIAGNOSTICS · Score: "));
    assert_eq!(human.matches("Verdict:").count(), 1, "{human}");
    assert_eq!(fixture.snapshot()?, before);
    Ok(())
}
