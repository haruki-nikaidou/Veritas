//! The tools of the MCP endpoint: every operation of the modules'
//! [`Toolset`]s, as the tool `<toolset>_<operation>`.
//!
//! No tool is written here. A module's `ai` directory holds its operations;
//! this turns each into a tool, lists a caller the tools it may use (the
//! toolsets' permission gate), and runs a call as the caller the admission
//! put in the request. A failure is a tool error the model reads.

use ai_toolset::{Effect, OpSpec, ToolError, Toolset, Toolsets};
use axum::http::request::Parts;
use rebac::Caller;
use rmcp::handler::server::common::{reject_cursor, schema_for_empty_input};
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
    Implementation, ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities,
    ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::Value;
use std::sync::Arc;

const INSTRUCTIONS: &str = "Veritas, a homelab for families. Tools are named \
     `<area>_<operation>` and run as the signed-in member; only the tools that member may use \
     are listed.";

/// One operation as a tool.
struct Entry {
    toolset: Arc<dyn Toolset>,
    op: &'static str,
    tool: Tool,
}

/// The MCP server over the toolsets.
#[derive(Clone)]
pub(super) struct ToolsetServer {
    /// Every operation, in the toolsets' order. Built once: every request
    /// clones the server.
    entries: Arc<[Entry]>,
}

/// What an MCP client is hinted about an operation of `effect`.
fn annotations(effect: Effect) -> ToolAnnotations {
    let annotations = ToolAnnotations::new();
    match effect {
        Effect::Read => annotations.read_only(true),
        Effect::Create => annotations.destructive(false),
        Effect::Update => annotations.destructive(false).idempotent(true),
        Effect::Destroy => annotations.destructive(true),
    }
}

/// `spec`, an operation of the toolset `namespace`, as a tool.
fn tool(namespace: &str, spec: &OpSpec) -> Tool {
    let input = spec.input.clone().unwrap_or_else(schema_for_empty_input);
    let tool = Tool::new(
        format!("{namespace}_{}", spec.name),
        spec.description,
        input,
    )
    .with_annotations(annotations(spec.effect));
    match &spec.output {
        Some(output) => tool.with_raw_output_schema(output.clone()),
        None => tool,
    }
}

/// The caller the admission authenticated.
fn caller(ctx: &RequestContext<RoleServer>) -> Result<Caller, ErrorData> {
    ctx.extensions
        .get::<Parts>()
        .and_then(|parts| parts.extensions.get::<Caller>())
        .cloned()
        .ok_or_else(|| ErrorData::internal_error("no authenticated caller", None))
}

impl ToolsetServer {
    pub(super) fn new(toolsets: &Toolsets) -> Self {
        let entries = toolsets
            .iter()
            .flat_map(|toolset| {
                // An MCP client has no script runtime and no files to hand,
                // so an operation that takes a VFD is not served.
                toolset
                    .ops()
                    .iter()
                    .filter(|spec| !spec.takes_files())
                    .map(move |spec| Entry {
                        toolset: toolset.clone(),
                        op: spec.name,
                        tool: tool(toolset.namespace(), spec),
                    })
            })
            .collect();
        Self { entries }
    }

    fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.tool.name == name)
    }

    /// The tools `caller` may use now: those its toolset's gate lets
    /// through.
    async fn permitted(&self, caller: &Caller) -> Result<Vec<Tool>, ToolError> {
        let mut tools = Vec::new();
        // The entries of one toolset are adjacent.
        for entries in self
            .entries
            .chunk_by(|a, b| Arc::ptr_eq(&a.toolset, &b.toolset))
        {
            let Some(first) = entries.first() else {
                continue;
            };
            let ops = first.toolset.permitted(caller).await?;
            tools.extend(
                entries
                    .iter()
                    .filter(|entry| ops.contains(&entry.op))
                    .map(|entry| entry.tool.clone()),
            );
        }
        Ok(tools)
    }
}

impl ServerHandler for ToolsetServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("veritas", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    #[tracing::instrument(skip_all)]
    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        let tools = self
            .permitted(&caller(&context)?)
            .await
            .map_err(|error| ErrorData::internal_error(error.to_string(), None))?;
        let result = ListToolsResult::with_all_items(tools);
        // The list is the caller's own, and changes with its roles: nobody
        // may share or keep it.
        let hints = context
            .protocol_version()
            .is_some_and(|version| version >= ProtocolVersion::V_2026_07_28);
        Ok(if hints {
            result.with_ttl_ms(0).with_cache_scope(CacheScope::Private)
        } else {
            result
        })
    }

    /// Every tool, whoever asks: the transport reads a tool's schema here.
    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.entry(name).map(|entry| entry.tool.clone())
    }

    /// The operation proves the caller's permission itself, so a tool the
    /// list left out answers `permission denied`.
    #[tracing::instrument(skip_all, fields(tool = %request.name))]
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let caller = caller(&context)?;
        let entry = self
            .entry(&request.name)
            .ok_or_else(|| ErrorData::invalid_params("tool not found", None))?;
        let args = request.arguments.map_or(Value::Null, Value::Object);
        let result = match entry.toolset.call(&caller, entry.op, args).await {
            Ok(value) => CallToolResult::structured(value),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
        };
        Ok(result.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_toolset::ToolFuture;
    use rebac::{AuthMethod, Subject};
    use std::time::SystemTime;
    use uuid::Uuid;

    const ADMIN: Uuid = Uuid::from_u128(1);

    /// `list` for everyone, `remove` for [`ADMIN`] only.
    struct Things {
        ops: Vec<OpSpec>,
    }

    impl Toolset for Things {
        fn namespace(&self) -> &'static str {
            "things"
        }

        fn description(&self) -> &'static str {
            "Things."
        }

        fn ops(&self) -> &[OpSpec] {
            &self.ops
        }

        fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
            Box::pin(async move {
                Ok(if caller.subject() == Subject::Member(ADMIN) {
                    vec!["list", "remove"]
                } else {
                    vec!["list"]
                })
            })
        }

        fn call<'a>(&'a self, _: &'a Caller, _: &'a str, _: Value) -> ToolFuture<'a, Value> {
            Box::pin(async { Ok(Value::Null) })
        }
    }

    fn server() -> ToolsetServer {
        ToolsetServer::new(&Toolsets::new(vec![Arc::new(Things {
            ops: vec![
                OpSpec::new("list", "List things.", Effect::Read),
                OpSpec::new("remove", "Remove a thing.", Effect::Destroy),
            ],
        })]))
    }

    #[allow(clippy::disallowed_methods)]
    fn member(id: Uuid) -> Caller {
        Caller::new(
            Subject::Member(id),
            Uuid::from_u128(9),
            SystemTime::UNIX_EPOCH,
            vec![AuthMethod::Passkey],
        )
    }

    async fn names(server: &ToolsetServer, caller: Uuid) -> Vec<String> {
        server
            .permitted(&member(caller))
            .await
            .unwrap()
            .into_iter()
            .map(|tool| tool.name.into_owned())
            .collect()
    }

    #[tokio::test]
    async fn a_caller_is_listed_only_the_tools_its_gate_lets_through() {
        let server = server();
        assert_eq!(
            names(&server, ADMIN).await,
            ["things_list", "things_remove"]
        );
        assert_eq!(names(&server, Uuid::from_u128(2)).await, ["things_list"]);
        // The transport still finds the schema of a tool the list left out.
        assert!(server.get_tool("things_remove").is_some());
    }

    #[test]
    fn an_operation_without_an_argument_takes_an_empty_object() {
        let tool = server().get_tool("things_list").unwrap();
        assert_eq!(tool.input_schema["type"], "object");
        assert_eq!(
            tool.annotations.and_then(|hints| hints.read_only_hint),
            Some(true)
        );
    }
}
