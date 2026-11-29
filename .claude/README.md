# .claude/ — 项目内 Claude 配置分工总纲

> 依据 Claude Code 官方机制(memory / skills / hooks / rules)与本仓实践,资产各司其职:

| 资产 | 职责 | 写入者 | 载入时机 | 本仓内容 |
| --- | --- | --- | --- | --- |
| **`../CLAUDE.md`**(仓根) | 项目常驻上下文:fork 定位 + 资产导航 + 仓规红线,只放"每个会话都要知道的事实" | 人(用户定稿) | 每会话首载 | fork 定位 / 验证纪律 / 开发体系闭环导航 |
| **`rules/*.md`** | 路径域规则:只在对应路径文件被触及时载入(省上下文) | 人 | 匹配 paths 时 | `mcp2cli-fork.md`(fork 纪律,待建) |
| **`skills/<名>/`** | 多步骤**过程**知识:按需载入(`/` 调用或语义匹配),不常驻 | 人 | 调用时 | `verify/`(验证与证据采集)/ `self-reflection/`(会话自省)/ `adr/`(需求跟踪账登记)/ `mcp2cli/`(本仓操作面) |
| **`memory/`** | 会话性状态 + 用户纠正的学习指针;固化决策进 docs/ 后只留指针 | Claude(auto) | 每会话 | (空,按需生长) |
| **`hooks/`** | **确定性强制**:必须拦或必须做的动作;CLAUDE.md 只是约定、hook 才是闸门 | 人 | 每次事件 | `archive-session.mjs`(SessionEnd 归档 transcript)/ `adr-trigger.mjs`(Stop 检测方向决定信号) |
| **`../.ad_records/`** | 需求跟踪账(要什么/做到哪/交了什么/满足没有,四节格式) | /adr skill | 登记/自省时 | (空,按需登记) |

## 判据(什么放哪)

- 每个会话都要的**事实** → CLAUDE.md;只对某类文件要的**规则** → rules(paths 域)
- **过程性**知识(步骤/流程)→ skill;**跨会话工作状态** → memory;**强制不可违反** → hook
- 决策/需求固化 → `.ad_records/`(经 /adr),memory 只留指针

## 体系工具(loop × graph)

| 工具 | 一句话 | 调用 |
| --- | --- | --- |
| `system-lint` | 资产一致性静态检查(skill 结构/CLAUDE 导航/hook 目标/ADR 收口/transport 词面对拍) | `node tools/system-lint.mjs` |
| `system-graph` | 全局依赖图:`health`(STALE 边 = 派生物滞后账;`ignore` 边 = 带理由的已裁定豁免)/ `deps <路径>`(改前反查要同步的面) | `node tools/system-graph.mjs health` |
| `archive-sessions` | 会话 transcript 增量归档(SessionEnd hook 自动 + 手动补漏) | `node tools/archive-sessions.mjs` |
| `intent-trace` | 从 transcript 重建每文件修改轨迹(自省源 1 的分析器) | `node tools/intent-trace.mjs .claude/sessions/<id>.jsonl` |
