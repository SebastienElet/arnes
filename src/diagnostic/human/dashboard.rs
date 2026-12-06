use super::{Colorizer, Diagnostic, HumanContext, HumanOptions, State, human_field};

const STATES: [(State, &str); 5] = [
    (State::Healthy, "H"),
    (State::Drift, "D"),
    (State::Warning, "W"),
    (State::Unsupported, "U"),
    (State::Error, "E"),
];

pub fn render(
    diagnostics: &[Diagnostic],
    context: &HumanContext,
    options: HumanOptions,
    score: Option<&str>,
) -> String {
    let color = options.colorizer();
    let (state, verdict) = verdict(diagnostics);
    let mut verdict = color.paint(state, format!("Verdict: {verdict}"));
    if let Some(score) = score {
        verdict.push_str(" · ");
        verdict.push_str(score);
    }
    let mut lines = vec![
        context.heading(None),
        verdict,
        String::new(),
        "Diagnostics by state / legend".to_owned(),
    ];
    let mut resources: Vec<(&str, Vec<&Diagnostic>)> = Vec::new();
    for diagnostic in diagnostics {
        match resources
            .iter_mut()
            .find(|(resource, _)| *resource == diagnostic.resource)
        {
            Some((_, group)) => group.push(diagnostic),
            None => resources.push((&diagnostic.resource, vec![diagnostic])),
        }
    }
    for (state, symbol, count) in counts(&diagnostics.iter().collect::<Vec<_>>()) {
        lines.push(color.paint(state, format!("  {symbol} {state}: {count}")));
    }
    let unit = resources
        .iter()
        .map(|(_, group)| group.len())
        .max()
        .unwrap_or(0)
        .div_ceil(20)
        .max(1);
    lines.extend([
        String::new(),
        "Bars: diagnostic counts (rounded up).".to_owned(),
        format!("1 symbol: up to {unit} per state."),
        "Exact totals follow each bar.".to_owned(),
    ]);
    for (resource, group) in resources {
        lines.push(format!("  {}", human_field(resource)));
        lines.push(format!("  {} {}", bar(&group, unit, color), group.len()));
    }
    lines.join("\n")
}

fn counts(diagnostics: &[&Diagnostic]) -> [(State, &'static str, usize); 5] {
    STATES.map(|(state, symbol)| {
        let count = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.state == state)
            .count();
        (state, symbol, count)
    })
}

fn bar(diagnostics: &[&Diagnostic], unit: usize, color: Colorizer) -> String {
    counts(diagnostics)
        .into_iter()
        .filter(|(_, _, count)| *count > 0)
        .map(|(state, symbol, count)| color.paint(state, symbol.repeat(count.div_ceil(unit))))
        .collect()
}

fn verdict(diagnostics: &[Diagnostic]) -> (State, &'static str) {
    let has = |state| {
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.state == state)
    };
    if has(State::Error) {
        return (State::Error, "INCOMPLETE");
    }
    if has(State::Drift) {
        return (State::Drift, "DRIFT DETECTED");
    }
    if !diagnostics.iter().any(|diagnostic| {
        diagnostic.resource != "manifest" && diagnostic.state != State::Unsupported
    }) {
        return (State::Unsupported, "NO APPLICABLE DIAGNOSTICS");
    }
    if has(State::Unsupported) {
        return (State::Unsupported, "INCOMPLETE");
    }
    if has(State::Warning) {
        return (State::Warning, "WARNINGS");
    }
    (State::Healthy, "HEALTHY")
}
