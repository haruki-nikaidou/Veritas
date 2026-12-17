//! What every module's `ai` layer shares. A module's `ai` directory holds
//! its [`ai_toolset::Toolset`]s: its operations as AI reaches them, each an
//! adapter like an [`rpc`](crate::rpc) handler. This is how a service's
//! failure reads to a model, the probe behind a toolset's permission gate,
//! and the two value conversions the operations' JSON needs.

use crate::Error;
use crate::rpc::guard;
use ai_toolset::ToolError;
use rebac::{Action, Caller, Object};
use time::PrimitiveDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;
use wakuwaku::proof::{Predicate, ValidateContext};

/// A refusal keeps its kind; anything else is logged here and reads as an
/// internal error, so `?` on a service call is enough in an operation.
impl From<Error> for ToolError {
    fn from(error: Error) -> Self {
        match error {
            Error::PermissionsDenied => Self::new("permission denied"),
            Error::InvalidInput => Self::new("invalid input"),
            Error::NotFound => Self::new("not found"),
            Error::StepUpRequired => Self::new("this operation needs a recent sign-in"),
            error => {
                tracing::error!(%error, "an AI operation failed");
                Self::internal()
            }
        }
    }
}

/// Whether `caller` satisfies the rule `P` on `object` now: what a
/// toolset's permission gate asks about an operation guarded by `P`. A
/// caller who only has to authenticate again is not hidden the operation:
/// its refusal says what to do.
pub async fn permits<O, P>(resolver: &P::Ctx, caller: &Caller, object: O) -> Result<bool, ToolError>
where
    O: Object,
    P: Predicate<Action<O>>,
    <P::Ctx as ValidateContext>::IoError: Into<Error>,
{
    match guard::<O, P>(resolver, caller.clone(), object).await {
        Ok(_) | Err(Error::StepUpRequired) => Ok(true),
        Err(Error::PermissionsDenied) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// An ID as operations take it: a UUID string.
pub fn id(text: &str) -> Result<Uuid, ToolError> {
    Uuid::parse_str(text).map_err(|_| ToolError::new("invalid ID"))
}

/// A stored UTC time as results carry it: an RFC 3339 string.
pub fn rfc3339(at: PrimitiveDateTime) -> String {
    at.assume_utc().format(&Rfc3339).unwrap_or_default()
}
