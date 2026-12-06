use arnes::diagnostic::{Diagnostic, State};
use std::collections::BTreeMap;

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Unavailable {
    NoApplicableControls,
    IncompleteVerification,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Score {
    pub conforming: usize,
    pub applicable: usize,
    pub unsupported: usize,
    pub percentage: Result<usize, Unavailable>,
}

pub(super) fn calculate(diagnostics: &[Diagnostic]) -> Score {
    let mut controls = BTreeMap::<_, Vec<_>>::new();
    for diagnostic in diagnostics {
        controls
            .entry(diagnostic.resource.as_str())
            .or_default()
            .push(diagnostic.state);
    }
    let applicable = controls
        .values()
        .filter(|states| states.iter().any(|state| *state != State::Unsupported))
        .collect::<Vec<_>>();
    let conforming = applicable
        .iter()
        .filter(|states| {
            states
                .iter()
                .all(|state| matches!(state, State::Healthy | State::Unsupported))
        })
        .count();
    let percentage = if diagnostics.iter().any(|entry| entry.state == State::Error) {
        Err(Unavailable::IncompleteVerification)
    } else {
        (conforming * 100)
            .checked_div(applicable.len())
            .ok_or(Unavailable::NoApplicableControls)
    };
    Score {
        conforming,
        applicable: applicable.len(),
        unsupported: controls.len() - applicable.len(),
        percentage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnostics(entries: &[(&str, State)]) -> Vec<Diagnostic> {
        entries
            .iter()
            .map(|(resource, state)| Diagnostic::new(*resource, *state, "finding"))
            .collect()
    }

    #[test]
    fn families_have_equal_weight_regardless_of_diagnostic_count() {
        let entries = diagnostics(&[
            ("config", State::Healthy),
            ("config", State::Healthy),
            ("skills", State::Healthy),
            ("skills", State::Drift),
            ("skills", State::Drift),
            ("hooks", State::Unsupported),
            ("hooks", State::Unsupported),
        ]);
        assert_eq!(
            calculate(&entries),
            Score {
                conforming: 1,
                applicable: 2,
                unsupported: 1,
                percentage: Ok(50),
            }
        );
    }

    #[test]
    fn warnings_are_not_conforming_and_percentage_is_rounded_down() {
        let entries = diagnostics(&[
            ("manifest", State::Healthy),
            ("config", State::Healthy),
            ("skills", State::Healthy),
            ("skills", State::Warning),
        ]);
        assert_eq!(
            calculate(&entries),
            Score {
                conforming: 2,
                applicable: 3,
                unsupported: 0,
                percentage: Ok(66),
            }
        );
    }

    #[test]
    fn unsupported_diagnostics_do_not_override_supported_results() {
        for (state, conforming, percentage) in [(State::Healthy, 1, 100), (State::Drift, 0, 0)] {
            let entries = diagnostics(&[("skills", state), ("skills", State::Unsupported)]);
            assert_eq!(
                calculate(&entries),
                Score {
                    conforming,
                    applicable: 1,
                    unsupported: 0,
                    percentage: Ok(percentage),
                }
            );
        }
    }

    #[test]
    fn empty_unsupported_and_incomplete_verifications_have_no_percentage() {
        for entries in [vec![], diagnostics(&[("hooks", State::Unsupported)])] {
            assert_eq!(
                calculate(&entries).percentage,
                Err(Unavailable::NoApplicableControls)
            );
        }
        let entries = diagnostics(&[("config", State::Healthy), ("skills", State::Error)]);
        assert_eq!(
            calculate(&entries),
            Score {
                conforming: 1,
                applicable: 2,
                unsupported: 0,
                percentage: Err(Unavailable::IncompleteVerification),
            }
        );
    }
}
