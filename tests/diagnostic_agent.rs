use arnes::diagnostic::{Diagnostic, HumanSection, Report, State};

#[test]
fn agent_report_sorts_findings_preserves_context_and_leaves_json_unchanged()
-> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let report = Report::new(vec![
        Diagnostic::new("skills", State::Warning, "budget exceeded")
            .with_human_section(HumanSection::new("claude:user", "CLAUDE")),
        Diagnostic::new("manifest", State::Healthy, "valid"),
        Diagnostic::new("rules", State::Unsupported, "cursor user rules unavailable"),
        Diagnostic::new("skills", State::Drift, "destination missing"),
        Diagnostic::new("config", State::Error, "settings unreadable"),
    ]);
    let before = report.json()?;
    assert_eq!(
        report.agent(),
        "drift skills: destination missing\n\
error config: settings unreadable\n\
unsupported rules: cursor user rules unavailable\n\
warning skills claude:user: budget exceeded\n\
summary incomplete: 1 error, 1 drift, 1 warning, 1 unsupported, 1 healthy"
    );
    assert_eq!(report.json()?, before);
    assert_eq!(report.exit_code(), 2);
    Ok(())
}

#[test]
fn agent_summary_distinguishes_clean_findings_and_incomplete_checks() {
    for (states, expected) in [
        (vec![State::Healthy], "clean"),
        (vec![State::Drift], "findings"),
        (vec![State::Warning], "findings"),
        (vec![State::Unsupported], "incomplete"),
        (vec![State::Error], "incomplete"),
        (vec![], "incomplete"),
    ] {
        let report = Report::new(
            states
                .into_iter()
                .map(|state| Diagnostic::new("skills", state, "result"))
                .collect(),
        );
        assert!(
            report
                .agent()
                .lines()
                .last()
                .is_some_and(|summary| summary.starts_with(&format!("summary {expected}:")))
        );
    }
}

#[test]
fn agent_report_escapes_controls_in_every_displayed_field() {
    let report = Report::new(vec![
        Diagnostic::new("skills\nconfig", State::Drift, "missing\r\n\t\u{1b}[31m")
            .with_human_section(HumanSection::new("claude:\tuser", "CLAUDE")),
    ]);
    assert_eq!(
        report.agent(),
        "drift skills\\nconfig claude:\\tuser: missing\\r\\n\\t\\u{1b}[31m\n\
summary findings: 0 error, 1 drift, 0 warning, 0 unsupported, 0 healthy"
    );
}
