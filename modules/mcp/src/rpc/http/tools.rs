//! The tools of the MCP endpoint: every operation of the modules'
//! [`Toolset`]s, as the tool `<toolset>_<operation>`.
//!
//! No tool is written here. A module's `ai` directory holds its operations;
//! this turns each into a tool, lists a caller the tools it may use (the
//! toolsets' permission gate), and runs a call as the caller the admission
//! put in the request. A failure is a tool error the model reads.

use ai_toolset::{Approver, Effect, OpCall, OpSpec, ToolError, ToolFuture, Toolset, Toolsets};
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

/// The approver of every MCP call. An MCP host asks its user before it
/// calls a tool, and a tool of a [`Effect::Destroy`] operation carries
/// `destructiveHint`, so the endpoint leaves approval to the client and
/// admits what it is sent.
struct ClientConfirms;

impl Approver for ClientConfirms {
    fn approve<'a>(&'a self, _: OpCall<'a>) -> ToolFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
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
    let input = spec
        .input
        .as_ref()
        .map_or_else(schema_for_empty_input, |input| input.schema.clone());
    let tool = Tool::new(
        format!("{namespace}_{}", spec.name),
        spec.description,
        input,
    )
    .with_annotations(annotations(spec.effect));
    match &spec.output {
        Some(output) => tool.with_raw_output_schema(output.schema.clone()),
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

    #[tracing::instrument(name = "mcp:list_tools", skip_all, fields(identity = tracing::field::Empty))]
    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        let caller = caller(&context)?;
        telemetry::record_identity(caller.subject());
        let tools = self
            .permitted(&caller)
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

    /// The operation's rule is proven before it runs, so a tool the list
    /// left out answers `permission denied`.
    // The name is client input, so only one that is a tool's names the span.
    #[tracing::instrument(
        name = "mcp:call_tool",
        skip_all,
        fields(
            otel.name = %format_args!(
                "mcp:{}",
                self.entry(&request.name).map_or("unknown", |entry| entry.tool.name.as_ref())
            ),
            identity = tracing::field::Empty,
        )
    )]
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let caller = caller(&context)?;
        telemetry::record_identity(caller.subject());
        let entry = self
            .entry(&request.name)
            .ok_or_else(|| ErrorData::invalid_params("tool not found", None))?;
        let args = request.arguments.map_or(Value::Null, Value::Object);
        let result = match entry
            .toolset
            .call(&caller, entry.op, args, &ClientConfirms)
            .await
        {
            Ok(value) => CallToolResult::structured(value),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
        };
        Ok(result.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_toolset::{NoArgs, OnOrganization, Operation, Operations, Proof, Toolbox, toolset};
    use rebac::{Action, AuthMethod, Organization, Subject};
    use std::time::SystemTime;
    use uuid::Uuid;
    use wakuwaku::proof::{CheckOrder, DeniedReason, Predicate, ValidateContext, ValidateError};

    const ADMIN: Uuid = Uuid::from_u128(1);

    static NOT_ADMIN: DeniedReason = DeniedReason("not the admin");

    /// What the rules are proven in: nothing, as they read only the caller.
    struct NoCtx;

    impl ValidateContext for NoCtx {
        type IoError = ToolError;
    }

    struct Anyone;

    impl Predicate<Action<Organization>> for Anyone {
        type Ctx = NoCtx;

        async fn check(
            _: &Action<Organization>,
            _: &NoCtx,
            _: CheckOrder,
        ) -> Result<Self, ValidateError<ToolError>> {
            Ok(Self)
        }
    }

    struct IsAdmin;

    impl Predicate<Action<Organization>> for IsAdmin {
        type Ctx = NoCtx;

        async fn check(
            action: &Action<Organization>,
            _: &NoCtx,
            _: CheckOrder,
        ) -> Result<Self, ValidateError<ToolError>> {
            (action.caller.subject() == Subject::Member(ADMIN))
                .then_some(Self)
                .ok_or(ValidateError::Deny(NOT_ADMIN))
        }
    }

    /// `list` for everyone, `remove` for [`ADMIN`] only.
    struct Things(NoCtx);

    impl Toolbox for Things {
        const NAMESPACE: &'static str = "things";
        const DESCRIPTION: &'static str = "Things.";
        type Ctx = NoCtx;

        fn ctx(&self) -> &NoCtx {
            &self.0
        }

        fn operations() -> Operations<Self> {
            Operations::new().with::<List>().with::<Remove>()
        }
    }

    struct List;

    impl Operation<Things> for List {
        const NAME: &'static str = "list";
        const DESCRIPTION: &'static str = "List things.";
        const EFFECT: Effect = Effect::Read;
        type Args = NoArgs;
        type Output = Vec<u32>;
        type Scope = OnOrganization;
        type Rule = Anyone;

        async fn run(_: &Things, _: Proof<Things, Self>, _: NoArgs) -> Result<Vec<u32>, ToolError> {
            Ok(Vec::new())
        }
    }

    struct Remove;

    impl Operation<Things> for Remove {
        const NAME: &'static str = "remove";
        const DESCRIPTION: &'static str = "Remove a thing.";
        const EFFECT: Effect = Effect::Destroy;
        type Args = NoArgs;
        type Output = bool;
        type Scope = OnOrganization;
        type Rule = IsAdmin;

        async fn run(_: &Things, _: Proof<Things, Self>, _: NoArgs) -> Result<bool, ToolError> {
            Ok(true)
        }
    }

    fn server() -> ToolsetServer {
        ToolsetServer::new(&Toolsets::new(vec![toolset(Things(NoCtx))]))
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
