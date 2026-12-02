# CLAUDE.md

mcp2cli(Windows 支持版)= 上游 [mcp2cli/source-code](https://github.com/mcp2cli/source-code) @ `1c514ff`(v0.1.10)的 fork:**把任意 MCP 服务器变成原生命令行工具**(工具→动词,资源→名词,prompt→工作流)。

## 仓定位与 remote 分工

- `origin` = raystyle/mcp2cli(**推这里**);`upstream` = mcp2cli/source-code(只读对拍,勿推)
- 本 fork 核心:Windows 全路径支持 + `server.headers` 静态头注入 + `legacy-sse` transport + 遥测默认关闭
- fork 改动清单正本 = README.md 文末表;每落一项差异必须同步该表

## 验证纪律(提交前)

`cargo test --lib`(N>0)+ `cargo clippy --all-targets --all-features`(基线 0 warning)+ `cargo fmt --all -- --check`;体系资产改动另过 `node tools/system-lint.mjs`。全流程与证据采集见 `/verify` skill。

## 开发体系闭环(loop × graph)

- **验证**:实现完成/提交前走 `/verify` skill
- **自省**:阶段性收口或用户说"自省"走 `/self-reflection` skill(三源分析:transcript + git 轨迹 + 上游/生态对拍)
- **需求跟踪账**:`.ad_records/`(要什么/做到哪/交了什么/满足没有);登记走 `/adr` skill;Stop hook 自动检测方向决定信号
- **会话归档**:config 插件(harness-plugins)session-archive hook 自动镜像;补漏 `harness-call hook session-archive`;轨迹分析 `harness-call trace .claude/sessions/<id>.jsonl`
- **依赖图**:`harness-call graph`(STALE 边 = 未闭环账)/ `harness-call graph deps <路径>`(改前反查;边表 `.claude/evo.json`)
- **ADR 记录**:`harness-call adr new/status/link/list`(sqlite 单源 `.adrs/adr.db`,本地自持 gitignore);md 历史存档 `.ad_records/migrated-archive.md` 进 git
- **体系一致性**:`harness-call lint`(六面 relations)——资产脱节即红,提交前过;transport 词面由 code_symbol_documented relations 把门

资产分工(skills/rules/hooks/memory 判据)见 `.claude/README.md`。

## 坑与纪律

- **node 传参**:体系工具用 Windows 盘符路径(`D:/repos/mcp2cli/...`);Git Bash 的 `/d/` 前缀 node 报 `Cannot find module 'D:\d\...'`
- **改 src 必查文档面**:`node tools/system-graph.mjs deps <路径>` 反查要同步的文档;transport/CLI/config 变更 → docs + man.rs + config.example.yaml 三面
- **TS LSP 前置**:本仓 `tools/*.mjs` 为纯 node 脚本(不触发 TS LSP);一旦要写 `.ts` 源码,先确保 workspace 装了 typescript
- git 提交尾行:`Co-Authored-By: Claude Code <noreply@anthropic.com>`
