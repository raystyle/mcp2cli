# ADR-001 遥测默认关闭

- 日期: 2026-11-27
- 状态: 已完成
- 相关: 无

## 需求

用户定调:本 fork 不做任何上报。上游 `telemetry.enabled` 默认 true(上报到 telemetry.mcp2cli.dev),不可接受;用户显式开启才允许报。

## 进度状态

- 2026-11-27:`default_enabled()` true→false;测试改显式 enabled(行为测试仍覆盖开启路径);README 移除遥测段、改动清单补第 6 项。

## 最终产物

- commit `8946aad`(遥测默认关闭 + Windows 测试修复一并落)
- `cargo test --lib` 200 全过、build 零 warning(commit message 实证)

## 是否满足需求

满足:默认路径零上报;开启路径行为测试仍覆盖(显式 enabled 测试)。
