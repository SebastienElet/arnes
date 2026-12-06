use super::score::{self, Unavailable};
use crate::cli::{DoctorArgs, Resource};
use arnes::diagnostic::{Diagnostic, HumanContext, HumanOptions, Report, State};
use arnes::manifest::{Agent, Scope};

pub(super) fn selection(args: &DoctorArgs) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(resource) = args.resource {
        parts.push(resource.key().to_owned());
    }
    if let Some(agent) = args.agent {
        parts.push(format!("{agent} agent"));
    }
    if let Some(scope) = args.scope {
        parts.push(format!("{scope} scope"));
    }
    if let Some(path) = &args.path {
        parts.push(format!("repository {}", path.display()));
    }
    if args.local {
        parts.push("--local (local prerequisites included)".to_owned());
    }
    (!parts.is_empty()).then(|| parts.join(" · ").replace('\r', "\\r").replace('\n', "\\n"))
}

pub(super) fn summary(diagnostics: &[Diagnostic]) -> String {
    let verdict = diagnostics
        .iter()
        .map(|entry| entry.state)
        .max_by_key(|state| match state {
            State::Error => 4,
            State::Drift => 3,
            State::Warning => 2,
            State::Healthy => 1,
            State::Unsupported => 0,
        });
    let verdict = verdict.map_or_else(|| "no diagnostics".to_owned(), |state| state.to_string());
    format!("Verdict: {verdict} · {}", score_summary(diagnostics))
}

fn score_summary(diagnostics: &[Diagnostic]) -> String {
    let score = score::calculate(diagnostics);
    let value = match score.percentage {
        Ok(percentage) => {
            let filled = percentage.checked_div(10).unwrap_or(0);
            format!(
                "{percentage}/100 [{}{}]",
                "#".repeat(filled),
                "-".repeat(10 - filled)
            )
        }
        Err(Unavailable::NoApplicableControls) => "unavailable (no applicable controls)".to_owned(),
        Err(Unavailable::IncompleteVerification) => {
            "unavailable (incomplete verification: error diagnostics)".to_owned()
        }
    };
    format!(
        "Score: {value} · {} conforming / {} applicable controls\nUnsupported controls: {} (excluded)",
        score.conforming, score.applicable, score.unsupported
    )
}

const DEFAULT_RESOURCES: [Resource; 10] = [
    Resource::Manifest,
    Resource::Config,
    Resource::Instructions,
    Resource::Skills,
    Resource::Prompts,
    Resource::Commands,
    Resource::Rules,
    Resource::Hooks,
    Resource::Mcp,
    Resource::Statusline,
];

pub(super) fn repository(
    diagnostics: Vec<Diagnostic>,
    path: &std::path::Path,
    options: HumanOptions,
) -> (String, u8) {
    let report = Report::new(diagnostics);
    let context =
        HumanContext::new("Skills").with_qualifier(format!("repository {}", path.display()));
    (report.human(&context, options), report.exit_code())
}

pub(super) fn human(
    diagnostics: Vec<Diagnostic>,
    resource: Option<Resource>,
    agent: Option<Agent>,
    scope: Option<Scope>,
    options: HumanOptions,
) -> (String, u8) {
    if resource.is_some() {
        let report = Report::new(diagnostics);
        return (
            report.human(&context(resource, agent, scope), options),
            report.exit_code(),
        );
    }

    let report = Report::new(diagnostics);
    let exit_code = report.exit_code();
    let mut dashboard_context = HumanContext::new("Doctor");
    if let Some(agent) = agent {
        dashboard_context = dashboard_context.with_qualifier(format!("{agent} agent"));
    }
    if let Some(scope) = scope {
        dashboard_context = dashboard_context.with_qualifier(format!("{scope} scope"));
    }
    let mut output = report.human_summary_with_score(
        &dashboard_context,
        options,
        &score_summary(report.diagnostics()),
    );
    let (sections, unclaimed) = default_sections(report.into_diagnostics());
    for (section, diagnostics) in sections {
        if diagnostics.is_empty()
            || (!options.includes_healthy()
                && diagnostics
                    .iter()
                    .all(|diagnostic| diagnostic.state == arnes::diagnostic::State::Healthy))
        {
            continue;
        }
        if !output.is_empty() {
            output.push_str("\n\n");
        }
        let section_scope = if matches!(section, Resource::Mcp | Resource::Statusline) {
            scope
        } else {
            scope.or(Some(Scope::User))
        };
        output.push_str(
            &Report::new(diagnostics).human(&context(Some(section), agent, section_scope), options),
        );
    }
    if !unclaimed.is_empty() {
        if !output.is_empty() {
            output.push_str("\n\n");
        }
        output.push_str(
            &Report::new(unclaimed).human(&HumanContext::new("Other resources"), options),
        );
    }
    (output, exit_code)
}

fn default_sections(
    diagnostics: Vec<Diagnostic>,
) -> (Vec<(Resource, Vec<Diagnostic>)>, Vec<Diagnostic>) {
    let mut sections = DEFAULT_RESOURCES.map(|resource| (resource, Vec::new()));
    let mut unclaimed = Vec::new();
    for diagnostic in diagnostics {
        match sections
            .iter_mut()
            .find(|(resource, _)| resource.key() == diagnostic.resource)
        {
            Some((_, section)) => section.push(diagnostic),
            None => unclaimed.push(diagnostic),
        }
    }
    (sections.into_iter().collect(), unclaimed)
}

fn context(resource: Option<Resource>, agent: Option<Agent>, scope: Option<Scope>) -> HumanContext {
    let resource = resource.unwrap_or(Resource::Manifest);
    let mut context = HumanContext::new(resource.heading());
    if resource != Resource::Manifest {
        if let Some(scope) = scope {
            context = context.with_qualifier(format!("{scope} scope"));
        }
        if let Some(agent) = agent {
            context = context.with_qualifier(format!("{agent} agent"));
        } else if resource == Resource::Skills {
            context = context.with_section_count("agent", "agents", "all agents");
        }
    }
    context
}

impl Resource {
    const fn key(self) -> &'static str {
        match self {
            Self::Manifest => "manifest",
            Self::Config => "config",
            Self::Instructions => "instructions",
            Self::Skills => "skills",
            Self::Prompts => "prompts",
            Self::Commands => "commands",
            Self::Rules => "rules",
            Self::Hooks => "hooks",
            Self::Mcp => "mcp",
            Self::Statusline => "statusline",
        }
    }

    const fn heading(self) -> &'static str {
        match self {
            Self::Manifest => "Manifest",
            Self::Config => "Config",
            Self::Instructions => "Instructions",
            Self::Skills => "Skills",
            Self::Prompts => "Prompts",
            Self::Commands => "Commands",
            Self::Rules => "Rules",
            Self::Hooks => "Hooks",
            Self::Mcp => "MCP",
            Self::Statusline => "Statusline",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arnes::diagnostic::State;

    #[test]
    fn preserves_diagnostics_for_an_unrecognized_resource() {
        let diagnostics = vec![Diagnostic::new("future-resource", State::Error, "failed")];
        let (output, exit_code) = human(diagnostics, None, None, None, HumanOptions::normal());
        assert!(output.contains("future-resource"));
        assert!(output.contains("failed"));
        assert_eq!(exit_code, 2);
    }

    #[test]
    fn findings_keep_their_context_below_the_dashboard() {
        use arnes::diagnostic::{HumanDetail, HumanSection};

        let diagnostics = [State::Warning, State::Error, State::Drift].map(|state| {
            Diagnostic::new("skills", state, "raw finding")
                .with_human("alpha", "destination missing")
                .with_human_details([HumanDetail::new("path", "/home/test/.claude/skills/alpha")])
                .with_human_section(HumanSection::new("claude:user", "CLAUDE"))
        });
        let (output, exit_code) =
            human(diagnostics.into(), None, None, None, HumanOptions::normal());
        let (_, findings) = output.split_once("\n\nSkills").unwrap_or_default();
        for state in ["WARNING", "ERROR", "DRIFT"] {
            assert!(
                findings.contains(&format!("{state} destination missing")),
                "{output}"
            );
        }
        assert!(findings.contains("CLAUDE"), "{output}");
        assert!(findings.contains("alpha"), "{output}");
        assert!(
            findings.contains("/home/test/.claude/skills/alpha"),
            "{output}"
        );
        assert_eq!(exit_code, 2);
    }
}
