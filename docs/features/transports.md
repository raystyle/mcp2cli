# Transports

mcp2cli supports four transport modes for connecting to MCP servers. Each transport handles the JSON-RPC communication layer differently.

---

## Overview

```mermaid
graph TB
    subgraph "mcp2cli"
        ENGINE["Protocol Engine"]
    end

    ENGINE -->|"JSON-RPC over HTTP"| HTTP["Streamable HTTP<br/>Remote servers"]
    ENGINE -->|"JSON-RPC over HTTP+SSE"| LSSE["Legacy SSE<br/>2024-11-05 servers"]
    ENGINE -->|"JSON-RPC over stdin/stdout"| STDIO["Stdio<br/>Local subprocesses"]
    ENGINE -->|"File-backed state"| DEMO["Demo<br/>Offline testing"]
```

| Transport | Config Value | When to Use |
|-----------|-------------|-------------|
| **Streamable HTTP** | `streamable_http` | Remote servers, production, shared infrastructure |
| **Legacy SSE** | `legacy_sse` | Servers implementing the 2024-11-05 HTTP+SSE dual-channel protocol |
| **Stdio** | `stdio` | Local development, testing, subprocess servers |
| **Demo** | `streamable_http` + `demo.invalid` endpoint | Learning, offline testing, CI fixtures |

---

## Streamable HTTP

Connects to a remote MCP server over HTTP with JSON-RPC request/response cycles and SSE (Server-Sent Events) for streaming. Both `http` (handy for local development) and `https` (TLS via rustls, required for real or authenticated servers) endpoints are supported.

### Configuration

```yaml
server:
  transport: streamable_http
  endpoint: http://127.0.0.1:3001/mcp     # plain HTTP for local/dev
```

For a real or authenticated server, use an `https` endpoint so the connection is encrypted with TLS (rustls):

```yaml
server:
  transport: streamable_http
  endpoint: https://mcp.example.com/email  # TLS via rustls
```

### How It Works

Behavior depends on the negotiated MCP protocol revision (see
[Protocol version selection](#protocol-version-selection)):

**MCP 2026-07-28 (stateless):**

1. **Era probe:** POSTs `server/discover`; a `DiscoverResult` selects the stateless revision
2. **No sessions:** the `Mcp-Session-Id` header is never sent
3. **Request metadata headers:** every POST carries `MCP-Protocol-Version`, `Mcp-Method`, and (for `tools/call` / `resources/read` / `prompts/get`) `Mcp-Name`; values outside the header-safe ASCII range use the spec's `=?base64?…?=` encoding
4. **Custom param headers:** tool parameters annotated with `x-mcp-header` in the input schema are mirrored as `Mcp-Param-*` headers; tools with invalid annotations are excluded from discovery
5. **SSE responses:** the server may stream request-scoped notifications followed by the final response
6. **Server input requests:** delivered as `resultType: "input_required"` results (MRTR) and resolved by retrying the request — never as server-initiated JSON-RPC requests
7. **Change notifications:** delivered on a `subscriptions/listen` POST response stream
8. **Cancellation:** closing the response stream cancels the request

**MCP 2025-11-25 (legacy):**

1. **Initialization:** sends `initialize` request with client capabilities
2. **Session negotiation:** server may return a session ID via `Mcp-Session-Id` header
3. **Operations:** each MCP operation is a POST with JSON-RPC body
4. **SSE responses:** the server can stream responses as SSE events
5. **Notifications:** server notifications arrive via the SSE stream

### Protocol version selection

By default (`server.protocol_version: auto`) mcp2cli probes with
`server/discover` and falls back to the 2025-11-25 `initialize` handshake
when the server does not answer with a recognised modern response — the
exact backward-compatibility algorithm from the 2026-07-28 spec. Pin a
revision to skip detection:

```yaml
server:
  transport: streamable_http
  endpoint: https://mcp.example.com/email
  protocol_version: "2026-07-28"   # or "2025-11-25", or auto (default)
```

### Authentication

Add an `Authorization` header automatically via `auth login`:

```bash
email auth login
# Prompted for token → stored in instances/<name>/tokens.json
# All subsequent requests include the Authorization header
```

### Running a Test Server

```bash
npx @modelcontextprotocol/server-everything streamableHttp
# Listening on http://127.0.0.1:3001/mcp
```

### Custom CA certificates (`SSL_CERT_FILE`)

By default, HTTPS connections trust the bundled Mozilla root set
(`webpki-roots`) — no system trust store is needed. In corporate
environments that run a TLS-inspection proxy (mitmproxy, ZScaler,
Cloudflare WARP, Fortinet, …), outbound HTTPS traffic is re-signed with a
private root CA that isn't in that bundle, and connections fail with:

```text
Error: streamable HTTP request failed: client error (Connect)
```

Set `SSL_CERT_FILE` to a PEM file containing the extra CA certificate(s)
to trust — the same convention curl, Python `requests`, Go's `net/http`,
and Ruby's OpenSSL bindings use:

```bash
export SSL_CERT_FILE=/opt/corp/mitmproxy-ca-cert.pem
email ls
```

The bundled roots are never removed — `SSL_CERT_FILE` only adds to the
trust store, and unsetting it restores the default behavior exactly. This
applies to every outbound HTTPS connection mcp2cli makes: the MCP
transport, telemetry shipping, and OAuth login. An unset or unreadable
`SSL_CERT_FILE` degrades to the bundled roots with a warning rather than
failing outright.

---

## Legacy SSE

> Windows fork addition: connects to servers implementing the **MCP 2024-11-05** HTTP+SSE dual-channel protocol — the transport shape the official TypeScript SDK's `SSEClientTransport` still supports. Use it when a server predates the streamable-HTTP revision and only exposes an SSE channel.

The protocol is dual-channel:

- **GET stream:** one long-lived SSE connection carries **all** server→client messages (responses and notifications)
- **First event `endpoint`:** the server announces the POST URL for client→server messages (relative paths resolve against the connection URL; cross-origin announcements are rejected)
- **POST channel:** client→server JSON-RPC messages are POSTed to that endpoint; the server replies `202 Accepted` (also `200`/`204` tolerated)

### Configuration

```yaml
server:
  transport: legacy_sse
  endpoint: http://127.0.0.1:8770/sse    # the SSE (GET) channel
```

Or ad-hoc from the CLI:

```bash
mcp2cli --url http://127.0.0.1:8770/sse --transport legacy-sse ls
```

(`--transport legacy-sse` accepts the kebab-case form; the config file uses the snake_case `legacy_sse`.)

### How It Works

1. **Connect:** mcp2cli opens the GET request and holds the streaming response body
2. **Endpoint discovery:** reads the first SSE `endpoint` event and resolves the POST URL (same-origin enforced)
3. **Handshake:** sends `initialize` as a POST; the response arrives on the GET stream
4. **Operations:** each MCP operation is a POST; responses and server notifications (logging, progress, list-changed) arrive on the GET stream
5. **Notifications:** forwarded through the standard handler pipeline — same surfacing as other transports

### Key Behaviors

- **Cross-origin POST rejection:** an `endpoint` announcement pointing at a different origin fails the connection — same protection as the official TS SDK
- **Session persistence:** if the server issues a session ID, it is carried on POSTs (2025-11-25 session semantics over the SSE shape)
- **Daemon compatible:** the GET stream is held by the connection owner; [Daemon Mode](daemon-mode.md) keeps it warm
- **Custom headers:** `server.headers` static injection applies to both channels (GET and POST)

### Running a Test Server

Any 2024-11-05-era server works, e.g. an Electron debugger MCP exposing `http://127.0.0.1:8770/sse`.

---

## Stdio

Spawns a local subprocess and communicates via line-delimited JSON-RPC over stdin/stdout.

### Configuration

```yaml
server:
  transport: stdio
  stdio:
    command: npx
    args: ['@modelcontextprotocol/server-everything']
    cwd: /path/to/project           # Optional working directory
    env:                             # Optional environment variables
      API_KEY: sk-abc123
      NODE_ENV: development
```

### How It Works

1. **Spawn:** mcp2cli starts the subprocess with the given command/args
2. **Initialize:** Sends JSON-RPC `initialize` over stdin
3. **Operations:** Writes JSON-RPC requests to stdin, reads responses from stdout
4. **Notifications:** Server notifications arrive on stdout between responses
5. **Shutdown:** Sends stdin EOF when done; subprocess exits

### Key Behaviors

- **Process lifetime:** The subprocess lives for the duration of the CLI command. Use [Daemon Mode](daemon-mode.md) to keep it alive.
- **stderr passthrough:** The subprocess stderr is inherited for debugging (server log messages appear in terminal)
- **Environment variables:** The `env` map is merged with the current environment

### Running a Test Server

```bash
# This is what mcp2cli spawns internally:
npx @modelcontextprotocol/server-everything
```

---

## Demo Mode

A file-backed backend that simulates an MCP server without network or subprocess. Ideal for learning and testing.

### Configuration

```yaml
server:
  transport: streamable_http
  endpoint: https://demo.invalid/mcp    # Magic demo endpoint
```

### How It Works

When the endpoint is `demo.invalid`, mcp2cli activates the demo backend:

- **Discovery:** Returns a static set of tools, resources, and prompts
- **Tool calls:** Echo back arguments with mock responses
- **State:** Persisted to `~/.local/share/mcp2cli/demo-remote-state.json`
- **No network:** Everything runs locally in-process

### Use Cases

- Learning mcp2cli without setting up a real server
- CI/CD tests that need deterministic MCP behavior
- Documentation examples

```bash
mcp2cli config init --name demo --app bridge \
  --transport streamable_http --endpoint https://demo.invalid/mcp

mcp2cli use demo
mcp2cli ls          # Shows demo capabilities
mcp2cli echo --message "hello"
```

---

## Ad-Hoc Transport Selection

Skip config files entirely with `--url` or `--stdio`:

```bash
# HTTP — creates ephemeral streamable_http config
mcp2cli --url http://127.0.0.1:3001/mcp ls

# Stdio — creates ephemeral stdio config
mcp2cli --stdio "npx @modelcontextprotocol/server-everything" ls

# Stdio with environment
mcp2cli --stdio "python server.py" --env API_KEY=secret echo --message test
```

See [Ad-Hoc Connections](ad-hoc-connections.md) for full details.

---

## Transport Comparison

| Feature | Streamable HTTP | Legacy SSE | Stdio | Demo |
|---------|----------------|------------|-------|------|
| Remote servers | ✅ | ✅ | ❌ | ❌ |
| Local subprocess | ❌ | ❌ | ✅ | ❌ |
| Offline operation | ❌ | ❌ | ❌ | ✅ |
| Session persistence | Via Mcp-Session-Id | Via session ID (if issued) | Process lifetime | File-backed |
| Auth support | ✅ Bearer tokens | ✅ Bearer tokens | ❌ | ❌ |
| SSE streaming | ✅ | ✅ (GET channel) | N/A | N/A |
| Daemon compatible | ✅ | ✅ | ✅ | ✅ |
| Startup latency | Network RTT | Network RTT + endpoint event | Process spawn | ~0ms |

---

## See Also

- [Ad-Hoc Connections](ad-hoc-connections.md) — `--url` and `--stdio` without config
- [Daemon Mode](daemon-mode.md) — keep connections warm
- [Configuration Reference](../reference/config-reference.md) — full server config options
