---
name: mcp2cli-fork
description: fork 维护纪律——改动必过五面同步、勿动上游语义、验证门基线
paths:
  - src/**
  - docs/**
  - README.md
  - config.example.yaml
  - Cargo.toml
  - .ad_records/**
---

# fork 维护纪律

- **五面同步**:行为变更必须回声五面——src 实现、docs 对应页(`system-graph deps <路径>` 反查)、man.rs、config.example.yaml、README fork 清单表。漏面即 STALE,graph health 会挂账
- **勿动上游语义**:fork 只做 Windows 补齐与显式列出的差异(headers/legacy-sse/遥测默认)。不重构上游逻辑、不顺手"改进"——与上游 diff 保持最小可审
- **改动清单是正本**:README「本 fork 改了什么」表编号递增,每项差异落一条;PR 描述/发布说明从这里派生
- **验证基线**:`cargo test --lib` N>0(当前 200)、clippy 0 warning、fmt clean——低于基线不提交
- **上游同步**:`git fetch upstream` 后先看 `git log main..upstream/main`;合并冲突优先保 fork 差异语义,上游重构大改时逐文件人工对拍
- 方向决定(新增/放弃 fork 能力、变更默认行为)→ `/adr` 登记,不只在 commit message 里留痕
