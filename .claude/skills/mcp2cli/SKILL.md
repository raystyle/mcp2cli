---
name: mcp2cli
description: 本仓操作面:fork 定位、验证命令、transport 面、文档同步义务。当要改 src/、补文档、发版或回答"这个仓怎么构建/验证"类问题时使用。
---

# mcp2cli — 本仓操作面

## 仓定位

- Windows 支持 fork,基底上游 `mcp2cli/source-code` @ `1c514ff`(v0.1.10),remote 分工:`origin` = raystyle/mcp2cli(推这里),`upstream` = mcp2cli/source-code(只读对拍)
- 改动清单正本 = README.md 文末「本 fork 改了什么」表;每落一项 fork 差异,清单必须同步
- 遥测默认关闭(ADR-001);legacy-sse transport 已实现(ADR-002,文档面挂账中)

## 意图 → 工具映射表

| 意图 | 命令 |
| --- | --- |
| 全量测试 | `cargo test --lib`(断言 N>0) |
| lint | `cargo clippy --all-targets --all-features`(基线 0 warning) |
| 格式 | `cargo fmt --all -- --check` |
| 构建 | `cargo build` |
| 体系一致性 | `node tools/system-lint.mjs` |
| 依赖图 | `node tools/system-graph.mjs health` / `deps <路径>` |
| 会话归档 | `node tools/archive-sessions.mjs` |
| 修改轨迹 | `node tools/intent-trace.mjs .claude/sessions/<id>.jsonl` |
| 上游对拍 | `git log upstream/main` / `git diff main upstream/main` |

## 关键纪律

- **改 src 必查文档面**:改动落点对应的文档(`system-graph deps <路径>` 反查);transport/CLI/config 行为变更 → 对应 docs/features|reference 页 + man.rs + config.example.yaml
- node 工具传参用 Windows 盘符路径(`D:/repos/mcp2cli/...`),Git Bash 的 `/d/` 前缀 node 不识别
- 验证全流程走 `/verify` skill;方向决定走 `/adr`

## 维护注意

- `src/mcp/client.rs`(4600+ 行)是 transport/协议核心,改动影响面最广
- man.rs 与 docs/reference/cli-reference.md 是双正本,CLI 面变更两边都要看
- system-graph 的 EDGES 表是同步义务清单,新事实源落盘时补边
