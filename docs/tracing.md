# Tracing

`app-server`, `torrent-agent`, `stream-agent` and
`ai-background-task-runner` can send traces to an
[OpenTelemetry](https://opentelemetry.io/) collector, or to anything else
that takes OTLP over gRPC, such as Jaeger or Tempo. It is off by default.

## Turning it on

Each program reads the same environment:

| Variable | Default | Meaning |
|---|---|---|
| `OTEL_ENABLED` | `false` | `true` sends traces |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | `http://localhost:4317` | the collector's OTLP/gRPC address; `https://` uses TLS |
| `OTEL_EXPORTER_OTLP_HEADERS` | none | headers of every export, as `key=value,…`, e.g. an API key |
| `OTEL_SERVICE_NAME` | the program's name | the service the traces are shown under |
| `OTEL_RESOURCE_ATTRIBUTES` | none | attributes of the process, e.g. `deployment.environment.name=home` |
| `OTEL_TRACES_SAMPLER`, `OTEL_TRACES_SAMPLER_ARG` | `parentbased_always_on` | which traces are kept, e.g. `parentbased_traceidratio` and `0.1` for a tenth |

The other variables of the
[OpenTelemetry SDK](https://opentelemetry.io/docs/specs/otel/configuration/sdk-environment-variables/)
work too. `RUST_LOG` filters the log lines only, not the traces. When the
collector is away, the programs run on, the spans are lost, and the log says
so.

To look at traces on one machine:

```sh
docker run --rm -p 16686:16686 -p 4317:4317 jaegertracing/jaeger:latest
OTEL_ENABLED=true app-server     # then open http://localhost:16686
```

## Reading a trace

A span is named after what it does:

| Name | What it is |
|---|---|
| `grpc:MemberService.CreateMember` | a gRPC call |
| `restful:/token` | a call of a public HTTP endpoint; `:id` stands for a part of the path |
| `mcp:torrents_list` | a tool an MCP client called |
| `Tool:torrents_list` | the same operation, whoever ran it: an MCP client or an agent |
| `Service:CreateMember` | an operation inside the server |
| `SQL-Transaction:CreateMemberFlow` | a database transaction, around its queries |
| `SQL:FindMember`, `Redis:TakeTicket` | a query |
| `Publish:MemberCreated`, `Consume:MemberCreated` | an event sent, and taken by a consumer |
| `Hook:MemberCreated` | what a consumer does about it |
| `Cron:ExpireSessionsJob` | a run of a periodic job |
| `Task:…` | a job of one of the agents beside the server |
| `LLM:…` | a run of an agent, or one call of its language model; `chat` and `execute_tool` are the AI library's own names inside it |
| `HTTP:…`, `SMTP:…`, `Bucket:…` | a call of another server: a website or API, the mail server, the object storage |

- `identity` is the member or service account the work was done for:
  `member:<id>` or `service-account:<id>`.
- A gRPC call is authenticated before it is handled, so its authentication
  is a trace of its own, beside the call's.
- An event is handled in the trace that published it, also in another
  process. What waits in the database instead (webhook deliveries, mail to
  send, tasks and submissions for the agents) starts a new trace when it is
  taken up: the database never holds a trace ID.
- The fields of a span are IDs, counts and states, never secrets, mail
  addresses, or what members and models wrote. A failed span also carries
  the error's text, the same as in the log, and that can name what it was
  about: a storage failure names the object, and so a member's file, and a
  mail server's reply can quote the address.

## Upgrading

An event sent by a program with tracing on can't be read by a version from
before tracing existed, which drops it. Turn `OTEL_ENABLED` on only once
every `app-server` runs a version that has it.
