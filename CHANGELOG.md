## 0.3.0 (2026-11-30)

Windows 支持 fork 首个全平台版本(daemon Windows 化 + install/PATH + legacy-sse transport)。

> 编号说明:fork 版本号跟随上游递增——上游已发 0.2.x,本版取 0.3.0 避让;
> crates.io/npm 的 mcp2cli 名归上游,fork 分发走 GitHub Release + install。

### Features

- **daemon:** Windows daemon mode via named pipe IPC — single-instance mutex
  modeled on herdr-core's core.lock (`daemon.lock` held for the daemon's whole
  lifetime, released by the OS on death), `daemon start/stop/status` fully
  wired, and CLI routing gated on the lock authority. Repeated invocations of
  the same config reuse one warm MCP session, fixing session-bound servers
  (e.g. ida-mcp worker leases) that broke under per-process sessions
- **install:** `mcp2cli install` / `uninstall` — user-level global command.
  Copies the binary into `%LOCALAPPDATA%\Programs\mcp2cli` (Unix:
  `~/.local/bin`) and registers the user PATH via the registry API (never
  `setx` — it truncates at 1024 chars) with a `WM_SETTINGCHANGE` broadcast;
  uninstall removes the binary and restores the PATH byte for byte
- **transports:** new `legacy_sse` transport — the MCP 2024-11-05 HTTP+SSE
  dual-channel client (GET stream carries all server→client messages, first
  `endpoint` event announces the POST URL, cross-origin rejected), matching
  the official TypeScript SDK's `SSEClientTransport`
- **headers:** `server.headers` static header injection on every HTTP request
  (Host pinning for DNS-rebinding-protected servers, custom auth headers)

### Fixes

- **windows:** full compile-and-run path (`vsock_shim`/`daemon`/`sinks` Unix
  paths cfg-gated; `link create` copies instead of symlinks; directory
  discovery falls back to `USERPROFILE`)
- **telemetry:** disabled by default (upstream ships opt-out, default on)
- **cli:** untouched JSON-schema defaults are no longer shipped to servers —
  "exactly one of X or Y" tool contracts stay valid; JSON `null` defaults no
  longer become literal `"null"` string defaults
- **daemon:** pipe names salted with the data-root hash (no cross-layout
  collisions), PID-reuse-proof status, detached spawn with non-inheritable
  stdio (no parent pipe leaks), `TerminateProcess` API fallback on stop

## 0.1.10 (2026-09-21)

### Features

- **cli:** publish an MCP server as a CLI under its own name

### Fixes

- **auth:** stop the OAuth callback racing the browser on macOS

### Docs

- branded CLI reference and publishing walkthrough

### ❤️ Thank You

- Andrii Tsok

## 0.1.9 (2026-09-20)

### Fixes

- **cli:** accept required fields from every argument form on mapped tools

### ❤️ Thank You

- Andrii Tsok

## 0.1.8 (2026-07-23)

### Features

- **telemetry:** migrate to telemetry.mcp2cli.dev, fix delivery, add insights

### ❤️ Thank You

- Andrii Tsok

## 0.1.7 (2026-07-23)

### Features

- **tls:** trust SSL_CERT_FILE custom CA certificates

### ❤️ Thank You

- Andrii Tsok

## 0.1.6 (2026-07-09)

### Features

- **mcp:** support MCP 2026-07-28 alongside 2025-11-25 with auto negotiation

### ❤️ Thank You

- Andrii Tsok

## 0.1.5 (2026-06-10)

### Fixes

- **auth,transport:** send bearer token over HTTPS and honor CI flags
- **cli:** stop `jobs list` panicking and show the real alias in help
- **cli:** render dynamic --help/--version instead of falling through

### Docs

- rename `work` sample to `email` app alias and fix CLI/auth/transport drift

### ❤️ Thank You

- Andrii Tsok

## 0.1.4 (2026-04-19)

### Fixes

- **cargo:** shorten keywords so crates.io accepts them

### ❤️ Thank You

- Andrii Tsok

## 0.1.3 (2026-04-19)

### Fixes

- **release:** patch Cargo.lock textually instead of via cargo check

### ❤️ Thank You

- Andrii Tsok

## 0.1.2 (2026-04-19)

### Fixes

- **ci:** use shasum on macOS where sha256sum is absent
- **install:** strip com.apple.quarantine so macOS Gatekeeper doesn't block
- **release:** backtick <Code> in changelog so GitHub doesn't parse it as HTML
- **release:** fan version bump out to Cargo.toml / Cargo.lock / llms-full.txt
- **release:** consolidate Nx git config at top level

### Docs

- correct time-to-first-command from 5 min to under a minute

### ❤️ Thank You

- Andrii Tsok

## 0.1.1 (2026-04-19)

### Features

- **release:** Nx release + multi-arch binary workflow + SHA256 install.sh
- **site:** add Astro-powered landing page + docs site for GitHub Pages
- **site:** switch to mcp2cli.dev custom domain
- **site:** fix terminal, add copy buttons + mermaid diagrams
- **site:** zsh-style code blocks, reorder landing, simplify hero CTAs
- **site:** one-command installer + subtle light-mode code blocks
- **site:** streamline header/footer
- **site:** render landing terminal through `<Code>` so it matches code blocks exactly
- **site:** MCP favicon, dark-by-default theme, brighter dark code palette
- **site:** bash-highlighted terminal + brighter dark-mode code palette
- **site:** add Demo header above the landing terminal
- **site:** vesper code theme, cool-slate light-mode code surface
- **site:** add INSTALL.md + SKILL.md to footer, relabel LLMs.txt
- **site:** replace cargo install fallback with AI-agent prompt
- **site:** interactive CLI demo on the landing (mpp.dev pattern)
- **site:** theme-aware interactive terminal + install section polish
- **site:** section anchors + rename demo eyebrow
- **site:** monochrome code-block theme matches interactive terminal
- **site:** unify code-block chrome between docs and interactive terminal
- **site:** restore zsh-style colour palette + highlight interactive terminal commands
- **site:** wizard stays as scrollback after a pick, TUI-style
- **site:** always tail the terminal + favicon as header logo
- **site:** switch dark code theme from vesper to one-dark-pro
- **site:** one-light theme + reliable terminal auto-tail
- **site:** turn protocol coverage into a card grid with direction arrows
- **site:** script the interactive terminal to cycle through fresh picks
- **site:** TSOK attribution sentence in footer
- **site:** emit OTLP/HTTP spans for page_view, link_click, code_copied
- **telemetry:** wire real HTTP shipping to telemetry.mcp2cli.dev/ingest
- **telemetry:** OTLP/HTTP JSON + web→install→first-run attribution
- **telemetry:** decouple CLI telemetry from website / installer

### Fixes

- **ci:** pnpm version-conflict + formatting drift
- **site:** drop duplicate H1 on every docs page
- **site:** stop interactive terminal from scrolling the page when the wizard appears
- **site:** align interactive-terminal palette to Shiki's bash colours
- **site:** finish aligning interactive-terminal palette with Shiki
- **site:** dark-mode code blocks actually render dark colours
- **site:** give the MCP-spec icon visible hover feedback
- **site:** add vertical gap between adjacent code blocks
- **site:** anchor targets no longer hidden behind sticky header
- **site:** resolve relative .md and repo-source links in docs
- **site:** give the 'Copied!' tooltip readable foreground

### Refactors

- **site:** smooth terminal auto-tail

### Docs

- improve source comments, remove internal docs, rewrite protocol coverage
- label bare code fences with inferred languages
- expose all three install flows on Getting Started + Install
- **install:** lead with the curl install.sh one-liner

### ❤️ Thank You

- Andrii Tsok