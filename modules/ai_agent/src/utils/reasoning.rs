//! The thinking levels a model takes, as a picker offers them.

use rig::catalog::ReasoningSupport;
use rig::completion::Reasoning;

/// The thinking levels a model takes, least first, by rig's names (`off`,
/// `minimal`, `low`, `medium`, `high`, `xhigh`, `max`), and the one it uses
/// when a request names none. No levels: it takes none, or rig's catalog
/// does not say which.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReasoningLevels {
    pub levels: Vec<&'static str>,
    /// The model's own level, when the catalog documents it and it is
    /// among `levels`.
    pub default: Option<&'static str>,
}

/// The levels of a model that reasons as `support` says: rig's reasoning
/// choices but the provider default, which a request names by naming none.
pub fn levels_of(support: &ReasoningSupport) -> ReasoningLevels {
    let levels: Vec<&'static str> = support
        .choices()
        .into_iter()
        .map(|choice| choice.name)
        .filter(|name| *name != "default")
        .collect();
    let default = support
        .default_effort()
        .map(|effort| effort.as_str())
        .filter(|name| levels.contains(name));
    ReasoningLevels { levels, default }
}

/// The setting level `name` is on a model that reasons as `support` says;
/// `None` for a level it does not take.
pub fn setting(support: &ReasoningSupport, name: &str) -> Option<Reasoning> {
    support.named(name).ok().and_then(|choice| choice.reasoning)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig::completion::Effort;

    #[test]
    fn levels_leave_out_the_provider_default_and_keep_the_order() {
        let listed = ReasoningSupport::Listed {
            levels: vec![Effort::Low, Effort::Medium, Effort::High],
            budget: None,
            can_disable: true,
            default: Some(Effort::Medium),
        };
        assert_eq!(
            levels_of(&listed),
            ReasoningLevels {
                levels: vec!["off", "low", "medium", "high"],
                default: Some("medium"),
            }
        );
        assert_eq!(
            setting(&listed, "high"),
            Some(Reasoning::Effort(Effort::High))
        );
        assert_eq!(setting(&listed, "max"), None);
    }

    #[test]
    fn a_budget_model_offers_named_budgets() {
        let budget = ReasoningSupport::Listed {
            levels: vec![],
            budget: Some(1024..=32_000),
            can_disable: false,
            default: None,
        };
        let levels = levels_of(&budget);
        assert_eq!(levels.levels, ["low", "medium", "high"]);
        assert_eq!(levels.default, None);
        assert!(matches!(
            setting(&budget, "low"),
            Some(Reasoning::Budget { .. })
        ));
    }

    #[test]
    fn a_model_whose_levels_are_unknown_offers_none() {
        let unknown = ReasoningSupport::Unknown {
            default: Some(Effort::High),
        };
        assert_eq!(levels_of(&unknown), ReasoningLevels::default());
        assert_eq!(
            levels_of(&ReasoningSupport::None),
            ReasoningLevels::default()
        );
        assert_eq!(setting(&unknown, "high"), None);
    }
}
