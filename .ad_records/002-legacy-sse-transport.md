# ADR-002 新增 legacy-sse transport

- 日期: 2026-11-27
- 状态: 已完成
- 相关: 无

## 需求

补 MCP 2024-11-05 HTTP+SSE 双通道形态支持:老服务器(electron-debugger 等)只有 SSE 通道,mcp2cli 连不上。

## 进度状态

- 2026-11-27:按官方 TypeScript SDK 的 SSEClientTransport 语义实现——GET 流承载全部服务器→客户端消息,首事件 `endpoint` 通告 POST 地址(相对解析+拒绝跨源),client→server 消息 POST(202/200/204 认可);单进程直持流式 body,通知经 handler 转发;transport 枚举/config 校验/CLI `--transport legacy-sse`/config show/man/package 全部贯通。

## 最终产物

- commit `694c6eb`
- 实测:electron-debugger :8770 真服务器——连接、握手、工具发现、tools/call 返回真实数据全通
- `cargo test --lib` 200 全过、build 零 warning
- README 已知限制改"已支持"、改动清单第 8 项

## 是否满足需求

满足:老 SSE 服务器可连可用;**但文档面未同步——`docs/features/transports.md` 零提及(system-graph STALE 边 + system-lint transport-enum finding 已挂账)**。
