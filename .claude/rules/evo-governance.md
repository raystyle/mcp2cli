---
paths:
  - ".claude/**"
  - "tools/**"
  - "CLAUDE.md"
---

# 体系治理纪律(消融后形态,clean 第三役 2026-12-03)

- **不再写本地 lint/graph/trace 工具**:体系面全走 harness-call(`lint`/`graph`/`trace`,harness-plugins config 插件);发现新检查需求 → 平移为 `.claude/evo.json` relations 声明,不写 mjs
- **不再注册本地 hook**:会话归档 = 插件 session-archive(SessionEnd);危险命令 = settings.json `permissions.deny`(原生);提醒类语义走 skill description 触发
- **ADR 记录走 `harness-call adr`**(sqlite 单源 `.adrs/adr.db`,**本地自持不进 git**,gitignore):new/status/link/list 命令面;`.ad_records/migrated-archive.md` 是 md 时代导出存档(进 git,历史真源)
- **改 `.claude/evo.json` 后跑 `harness-call lint`**:relations 声明即门,拼写错会红
- **对拍纪律**:换用插件工具前先本地基线留证;结构指标(数文件/事件数)不一致 = 插件 bug,修插件不回退
