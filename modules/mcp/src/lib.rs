//! # `mcp`: the Model Context Protocol server
//!
//! A Streamable HTTP MCP endpoint, served by `app-server`'s `mcp` worker.
//! It is an OAuth 2.0 resource server whose authorization server is the
//! OIDC provider of `connection`: it publishes its protected resource
//! metadata (RFC 9728), challenges requests without a token, and accepts an
//! access token only when the OIDC application it was issued to is listed
//! in `@mcp/server` ([`config::McpServerConfig`]).
//!
//! Its tools run as the signed-in member, through the same permission
//! proofs as the gRPC API.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

pub mod config;
pub mod rpc;
pub mod services;
