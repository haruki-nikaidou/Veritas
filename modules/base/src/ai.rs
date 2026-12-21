//! What every module's `ai` layer shares. A module's `ai` directory holds
//! its [`ai_toolset::Toolbox`]es: its operations as AI reaches them, each an
//! adapter like an [`rpc`](crate::rpc) handler. This is how a service's
//! failure reads to a model, and the two value conversions the operations'
//! JSON needs.

use crate::Error;
use ai_toolset::ToolError;
use time::PrimitiveDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

/// A refusal keeps its kind; anything else is logged here and reads as an
/// internal error, so `?` on a service call is enough in an operation.
impl From<Error> for ToolError {
    fn from(error: Error) -> Self {
        match error {
            Error::PermissionsDenied => Self::permission_denied(),
            Error::InvalidInput => Self::new("invalid input"),
            Error::NotFound => Self::new("not found"),
            Error::StepUpRequired => Self::step_up_required(),
            error => {
                tracing::error!(%error, "an AI operation failed");
                Self::internal()
            }
        }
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
