---
name: verify
description: 验证流程:跑本仓检查门 + 采集防假证据(退出码断言、测试数非零、新测试先红后绿、实弹优先于静态检查)+ 证据落盘。当实现完成待验证、提交前、或用户要求"验证这个改动"时使用。
---

# verify — 验证与证据采集流程

## 步骤

1. **确定验证域**:按改动落点选检查门组合:

   | 改动落点 | 检查门 |
   | --- | --- |
   | `src/**`(Rust) | `cargo test --lib`(测试数断言)+ `cargo clippy --all-targets --all-features`(与基线 warning 数对照,本仓基线 = 0)+ `cargo fmt --all -- --check` |
   | `tools/*.mjs`(体系工具) | `node tools/system-lint.mjs` + 针对性手跑(health/deps/归档各模式) |
   | `.claude/**`(体系资产) | `node tools/system-lint.mjs`(资产一致性)+ `node tools/system-graph.mjs health`(STALE 边裁定) |
   | `docs/**` | `node tools/system-graph.mjs health` 须从 STALE 转 OK(或带裁定) |
   | `site/**` | 文档站构建(`site/` 的 build 脚本,若环境可用) |

2. **跑门 + 断言退出码**:命令失败时不得继续宣称"完成";`cmd1 && cmd2` 链中每一环的退出码都要可见,不用 `;` 吞。

3. **防假测试证据**:
   - 测试数非零:`cargo test --lib` 输出 `N passed` 且 N>0;N=0 的"全绿"是失败
   - **新测试先红后绿**:本次新增的测试,先故意破坏被测逻辑确认它失败,再恢复确认通过;先红后绿的过程记入证据
   - 有 SKIP/ignored 的测试,逐条列出原因
   - clippy 与基线对照:改动前先取 HEAD 基线 warning 计数,改后不高于基线(净增即修;本仓基线 0)

4. **实弹优先于静态**:type-check/单测过了 ≠ 功能对——transport 改动要连真服务器实测(先例:legacy-sse 用 electron-debugger :8770 实测),CLI 改动要真跑命令看输出。

5. **证据落盘**:关键输出记入 commit message 摘要或 `.ad_records/` 对应 ADR 的"最终产物"节;失败与通过均保留。

6. **失败回路**:失败 ≤3 轮——修实现/改计划/重研究由你判断并记录;第 3 轮仍失败强制停下报告用户。

## 纪律

- 部分环境缺工具(cargo 不可用、site 构建依赖缺)时**显式报告哪项被跳过**,不得静默当作通过
- 验收结论里的每个"通过"都要能指到一条实跑证据(命令+退出码/端口/页面)
- Windows 环境:命令一律走本会话 shell;`node` 工具传参用 Windows 盘符路径(`D:/repos/mcp2cli/...`),Git Bash 的 `/d/` 前缀 node 不识别
