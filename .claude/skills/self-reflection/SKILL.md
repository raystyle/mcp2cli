---
name: self-reflection
description: 会话自省与递归自进化流程:三源分析(历史对话 transcript/git 轨迹/先例对照)提炼修正模式,晋级 rule/skill/hook/lint,驱动 loop 与 graph 迭代。当阶段性收口时、或用户要求"自省一次"时使用。
---

# self-reflection — 会话自省与递归自进化(loop × graph)

> 核心公式:自省 = **三源分析提炼**(历史对话 + git 轨迹 + 先例对照)→ **裁定晋级**(ADR / rule·skill·hook·lint)→ **验证验收**(lint 全绿 / graph STALE 归零或裁定 / 新检查先红后绿)→ 驱动下一轮 loop 与 graph 迭代。

## 输入(三源)

- **源 1 历史对话**:`.claude/sessions/<id>.jsonl`。**第 0 步先同步**:`node tools/archive-sessions.mjs`(增量归档;SessionEnd hook 依赖会话真结束,进行中/异常退出的会话靠这一步补)
- **源 2 git 轨迹**:`git log --stat` 逐文件修改轨迹、commit 密度、同文件跨 commit 反复改(= 写前没想清的返工信号)
- **源 3 先例对照**:上游 `mcp2cli/source-code` 的实现(已 fetch 为 `upstream` remote,直接 `git log upstream/main` / `git diff main upstream/main` 对拍);生态对拍经 gh-mcp(code/issues/PR 搜索,同类 MCP CLI 工具的坑史)。不可达时降级仓内,结论注明"本轮未在线搜"。

## 步骤

0. **loop/graph 联动基线**:
   - `node tools/archive-sessions.mjs`(源 1 补漏)
   - `node tools/system-lint.mjs`(全绿才可采信本自省的"体系健康"结论;红则先修)
   - `node tools/system-graph.mjs health`(STALE 边 = 派生物滞后信号,逐条裁定:同步/不修并记理由——这些是**体系自己的未闭环账**,与行为修正模式同级进第 4 步裁定)
   - `.ad_records/` 状态面(adr-closure 检查的输出):悬空 ADR = 需求层未闭环,同样进裁定

1. **量化画像**(源 1,意图 trace):

   ```bash
   node tools/intent-trace.mjs .claude/sessions/<id>.jsonl --limit 10
   ```

   采集四组数:文件数 / 文件事件数 / 用户指令数(真实 prompt,剔除 tool_result)/ 中断数。同窗口二次自省只看增量。

1b. **git 轨迹画像**(源 2):窗口内 `git log --stat --since <起点>`;找同文件跨 commit 反复改、大 diff 后紧跟 revert/amend、commit 信息与 diff 不符。

2. **提炼修正模式**——五类信号:

   | 信号 | 数据特征 | 含义 |
   | --- | --- | --- |
   | 重复指令 | 同一意图 prompt ≥2 次 | 我第一次没做对 |
   | 术语/概念纠正 | prompt 含"不要 X 应该 Y" | 概念漂移,需术语铁律 |
   | 架构/边界裁定 | prompt 涉及目录归属/什么不是什么 | 边界未定义或被违反(→ADR 候选,方向决定) |
   | 卡壳重试 | 同文件同意图连续编辑 ≥3 次 / git 同文件跨 commit 反复 | 修法低效或设计未定 |
   | 中断集群 | 某时段中断密度显著高于均值 | 方向跑偏,用户在拉回 |

3. **对照先例**(源 3):每条模式问——上游怎么实现的(`git diff`/`git log upstream/main`)?生态同类工具踩过什么坑(gh-mcp issues/PR)?本仓 git 轨迹里有没有同型坑?三问有答案 = 吸收项;无档 = 候选清单等用户点名。

   对拍纪律:**对拍结论是线索不是事实**——引用任何"差距/缺失"结论前先对本仓源码 grep 验证。

4. **裁定改进动作**——裁定对象三族:①行为修正模式(第 2 步信号);②**体系未闭环账**(第 0 步的 graph STALE/ADR 悬空/lint 红);③**先例吸收项**(第 3 步)。每项必须落为下列之一,否则记入未晋级教训候选(带指纹:信号描述归一化短句;同指纹跨会话累积 corroborations 计数,≥2 的候选是下次自省的强制裁定项):

   - **rule**(`.claude/rules/`):跨会话方法纪律
   - **skill**(`.claude/skills/`):多步过程
   - **hook**(`.claude/hooks/`):必须机械强制的
   - **lint 检查项**(`tools/system-lint.mjs`):可静态判定的模式
   - **graph 边**(`tools/system-graph.mjs` 的 EDGES):事实源→派生物的同步义务
   - **ADR**(`.ad_records/`):用户方向决定(需用户确认)
   - **不改**:明确写出为什么不改

   纪律:修正是**改结构不是改文档**——优先机械检查(lint/hook),其次流程(skill/rule),最后才靠人记忆。

   **候选晋级/软忘判据(数字化;避免模型即兴)**——每条候选按信号打分:

   | 信号 | 权重 |
   | --- | --- |
   | 用户明示确认(名字进了 rule/ADR) | +5 |
   | 同指纹出现 ≥3 次 | +3 |
   | 最近 30 天内再次出现 | +2 |
   | 30 天无新 corroborations | 软忘候选(-2) |

   晋级条件:分数 ≥3 且无软忘标记;软忘条件:30 天无新证据且未被晋级 → 从指纹表移出(移出前在 ADR/README 记一行去向)。

5. **定义验证指标**——每项改进回答"如何证明它生效了":

   | 改进类型 | 验证方式(下次自省对照) |
   | --- | --- |
   | lint 项 | 先红(造违例)后绿;之后违例数恒 0 |
   | rule | 对应信号在下次自省不再现 |
   | hook | 触发日志可见 |
   | graph 边 | STALE → OK 或裁定 ignore |
   | 流程类 | 该场景返工率(卡壳段/中断数)环比降 |

6. **落盘**:结论写 `.claude/memory/`(会话性)或 ADR(用户方向);带数据不写叙事。候选指纹表:

   ```markdown
   | 指纹(归一化短句) | 首现会话/日期 | corroborations |
   | --- | --- | --- |
   | 「X 不熟先写了再改」 | <id> / 2026-11-28 | 2(+1 于 xx) |
   ```

## 验证改进(下次自省的第 0 步)

对照上次自省的改进清单:每项验证指标是否兑现;未兑现的回炉(改检查/改流程/或承认不改)。
