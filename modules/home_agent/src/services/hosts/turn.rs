//! `turn`: what the agent decides about the turn it is taking.

use super::{answer, args, method, no_such_method};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize, Deserialize, JsonSchema)]
struct TurnSettings {
    /// Whether the member is notified when this turn ends; false until set.
    #[serde(rename = "notifyUser")]
    notify_user: bool,
}

/// The `turn` global of one turn.
pub struct TurnHost {
    /// Whether to notify the member when the turn ends; `None` in a turn the
    /// member started, which notifies nobody.
    notify_user: Option<Arc<AtomicBool>>,
}

impl TurnHost {
    pub const fn new(notify_user: Option<Arc<AtomicBool>>) -> Self {
        Self { notify_user }
    }

    fn call(&self, method: &str, arguments: Vec<Value>) -> Result<Value, HostError> {
        match method {
            "set" => {
                let settings: TurnSettings = args(arguments)?;
                let Some(notify_user) = &self.notify_user else {
                    return Err(HostError::new(
                        "the member started this turn and reads your reply: notifyUser is for a \
                         turn that a notice from Veritas started",
                    ));
                };
                notify_user.store(settings.notify_user, Ordering::Relaxed);
                answer(settings)
            }
            other => Err(no_such_method(other)),
        }
    }
}

impl HostObject for TurnHost {
    fn name(&self) -> &'static str {
        "turn"
    }

    fn description(&self) -> &'static str {
        "The turn you are taking now."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![method::<TurnSettings, TurnSettings>(
            "set",
            "In a turn started by the end of a copy, task or submission, decide whether the \
             member is notified when it ends. They are not unless you set `notifyUser: true`. \
             The last call counts. Throws in a turn the member started.",
        )]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(std::future::ready(self.call(method, args)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_last_call_counts_and_a_bad_one_changes_nothing() {
        let notify = Arc::new(AtomicBool::new(false));
        let host = TurnHost::new(Some(notify.clone()));
        let set = |argument: Value| host.call("set", vec![argument]);

        assert_eq!(
            set(json!({ "notifyUser": true })).unwrap(),
            json!({ "notifyUser": true })
        );
        assert!(notify.load(Ordering::Relaxed));
        for bad in [
            json!({}),
            json!({ "notify_user": false }),
            json!({ "notifyUser": "no" }),
        ] {
            assert!(set(bad).is_err());
            assert!(notify.load(Ordering::Relaxed));
        }
        set(json!({ "notifyUser": false })).unwrap();
        assert!(!notify.load(Ordering::Relaxed));
    }
}
