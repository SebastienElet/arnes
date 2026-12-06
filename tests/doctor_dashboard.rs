#![cfg(test)]
use arnes::diagnostic::{ColorMode, Diagnostic, HumanContext, HumanOptions, Report, State};

fn summary(diagnostics: Vec<Diagnostic>) -> String {
    Report::new(diagnostics).human_summary(&HumanContext::new("Doctor"), HumanOptions::normal())
}

#[test]
fn every_state_has_a_count_and_a_distinct_bar_symbol() {
    let output = summary(vec![
        Diagnostic::new("rules", State::Healthy, "current"),
        Diagnostic::new("rules", State::Drift, "missing"),
        Diagnostic::new("rules", State::Warning, "review"),
        Diagnostic::new("rules", State::Unsupported, "unavailable"),
        Diagnostic::new("rules", State::Error, "unreadable"),
        Diagnostic::new("skills", State::Healthy, "current"),
        Diagnostic::new("skills", State::Healthy, "current"),
    ]);
    assert!(output.contains("Verdict: INCOMPLETE\n"), "{output}");
    for label in [
        "H healthy: 3",
        "D drift: 1",
        "W warning: 1",
        "U unsupported: 1",
        "E error: 1",
    ] {
        assert!(output.contains(label), "{output}");
    }
    assert!(output.contains("Bars: diagnostic counts (rounded up)."));
    assert!(output.contains("1 symbol: up to 1 per state."));
    assert!(
        output.contains("  rules\n  HDWUE 5\n  skills\n  HH 2"),
        "{output}"
    );
}

#[test]
fn bars_share_a_scale_and_keep_rare_states_visible_in_forty_columns() {
    let mut diagnostics = (0..41)
        .map(|_| Diagnostic::new("instructions", State::Healthy, "current"))
        .collect::<Vec<_>>();
    diagnostics.extend(
        [
            State::Drift,
            State::Warning,
            State::Unsupported,
            State::Error,
        ]
        .map(|state| Diagnostic::new("instructions", state, "finding")),
    );
    diagnostics.extend((0..3).map(|_| Diagnostic::new("skills", State::Healthy, "current")));
    let output = summary(diagnostics);
    assert!(output.contains("1 symbol: up to 3 per state."));
    assert!(
        output.contains("  HHHHHHHHHHHHHHDWUE 45\n  skills\n  H 3"),
        "{output}"
    );
    assert!(
        output.lines().all(|line| line.chars().count() <= 40),
        "{output}"
    );
}

#[test]
fn healthy_drift_warning_incomplete_and_inapplicable_runs_are_distinct() {
    for (states, expected) in [
        (vec![State::Healthy], "HEALTHY"),
        (vec![State::Drift], "DRIFT DETECTED"),
        (vec![State::Warning], "WARNINGS"),
        (vec![State::Healthy, State::Unsupported], "INCOMPLETE"),
        (vec![State::Error], "INCOMPLETE"),
        (vec![State::Unsupported], "NO APPLICABLE DIAGNOSTICS"),
        (vec![], "NO APPLICABLE DIAGNOSTICS"),
    ] {
        let mut diagnostics = vec![Diagnostic::new("manifest", State::Healthy, "valid")];
        diagnostics.extend(
            states
                .into_iter()
                .map(|state| Diagnostic::new("skills", state, "finding")),
        );
        let output = summary(diagnostics);
        assert!(
            output.contains(&format!("Verdict: {expected}\n")),
            "{output}"
        );
    }
    assert!(summary(vec![]).contains("NO APPLICABLE DIAGNOSTICS"));
}

#[test]
fn color_only_changes_styling_including_the_graph() {
    let report = Report::new(
        [
            State::Healthy,
            State::Drift,
            State::Warning,
            State::Unsupported,
            State::Error,
        ]
        .map(|state| Diagnostic::new("skills", state, "finding"))
        .into(),
    );
    let context = HumanContext::new("Doctor");
    let plain = report.human_summary(&context, HumanOptions::normal());
    let colored = report.human_summary(
        &context,
        HumanOptions::normal().with_color(ColorMode::Always, false, None),
    );
    assert!(colored.contains("\x1b[32mH\x1b[0m\x1b[33mD\x1b[0m"));
    let stripped = ["\x1b[31m", "\x1b[32m", "\x1b[33m", "\x1b[36m", "\x1b[0m"]
        .into_iter()
        .fold(colored, |text, sequence| text.replace(sequence, ""));
    assert_eq!(stripped, plain);
    assert_eq!(
        report.human_summary(
            &context,
            HumanOptions::normal().with_color(ColorMode::Never, true, None),
        ),
        plain
    );
}
