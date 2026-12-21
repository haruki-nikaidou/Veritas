//! The stream agent: a program beside ffmpeg that claims submissions from
//! `app-server`, downloads each from the platform bucket, checks it
//! ([`probe`]), splits it into HLS by copying ([`split`]) and uploads the
//! tracks' files back.

pub mod probe;
pub mod split;
mod uplink;
mod work;

pub use uplink::{AgentConfig, AgentError, run};
pub use work::{Packaged, Rejected, package};
