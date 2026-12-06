use super::{Diagnostic, State};

pub(super) fn render(diagnostics: &[Diagnostic]) -> String {
    let mut lines = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.state != State::Healthy)
        .map(|diagnostic| {
            let context = diagnostic
                .section()
                .map_or_else(String::new, |section| format!(" {}", section.key()));
            let message = diagnostic.finding.as_ref().map_or_else(
                || diagnostic.message.clone(),
                |finding| {
                    format!(
                        "{}:{} {} {}{}",
                        finding.file.display(),
                        finding.line,
                        finding.rule,
                        finding.measurement,
                        finding
                            .tokenizer
                            .map_or_else(String::new, |name| format!(" {name}"))
                    )
                },
            );
            let line = format!(
                "{} {}{}: {}",
                diagnostic.state, diagnostic.resource, context, message
            );
            line.chars()
                .map(|character| {
                    if character.is_control() {
                        character.escape_default().to_string()
                    } else {
                        character.to_string()
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    lines.sort_unstable();
    let [errors, drift, warnings, unsupported, healthy] = [
        State::Error,
        State::Drift,
        State::Warning,
        State::Unsupported,
        State::Healthy,
    ]
    .map(|state| {
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.state == state)
            .count()
    });
    let status = if diagnostics.is_empty() || errors > 0 || unsupported > 0 {
        "incomplete"
    } else if drift > 0 || warnings > 0 {
        "findings"
    } else {
        "clean"
    };
    lines.push(format!(
        "summary {status}: {errors} error, {drift} drift, {warnings} warning, {unsupported} unsupported, {healthy} healthy"
    ));
    lines.join("\n")
}
