# ADR-0001:遥测默认关闭

状态: 已完成
日期: 2026-12-03

## 需求

用户定调:本 fork 不做任何上报。上游 `telemetry.enabled` 默认 true(上报到 telemetry.mcp2cli.dev),不可接受;用户显式开启才允许报。

## 进度状态

- 2026-11-27:`default_enabled()` true→false;测试改显式 enabled(行为测试仍覆盖开启路径);README 移除遥测段、改动清单补第 6 项。

## 最终产物

- commit `8946aad`(遥测默认关闭 + Windows 测试修复一并落)
- `cargo test --lib` 200 全过、build 零 warning(commit message 实证)

## 是否满足需求

满足:默认路径零上报;开启路径行为测试仍覆盖(显式 enabled 测试)。


---
# ADR-0002:新增 legacy-sse transport

状态: 已完成
日期: 2026-12-03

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


---
# ADR-0003:mcp2cli 系统级安装(install + PATH 注册)

状态: 已完成
日期: 2026-12-03

## 需求

用户原话:"mcp2cli 应该有 install 目录可以安装到系统用户应用目录 还要加入 PATH"、"mcp2cli 应该是系统全局命令"——mcp2cli 需要 `install` 能力:把二进制装进用户应用目录并注册 PATH,成为系统全局命令;对应应有卸载。

现有 `link create` 只在二进制所在目录建别名,不覆盖"装到系统位置"的需求。

## 进度状态

- 2026-11-30 提案起草。
- 2026-11-30 用户三问三定(全按推荐):①Windows 装 `%LOCALAPPDATA%\Programs\mcp2cli`(Unix `~/.local/bin`);②Windows 用户注册表自动注册;③`uninstall` 一并实现。
- 2026-11-30 实施完成:`install`/`uninstall` 两命令(CLI 面/dispatch 路由/host handler/platform 注册表操作),实弹验收通过。

## 最终产物

- `mcp2cli install [--dir] [--no-path] [--force]` / `mcp2cli uninstall [--dir] [--keep-path]`
- `src/platform.rs`:默认目录解析 + `add_to_user_path`/`remove_from_user_path`(HKCU\Environment 注册表 API,`RegGetValueW`/`RegSetValueExW`/`RegCreateKeyW`,**不用 setx**——1024 字符截断毁长 PATH;`SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE)` 广播,新终端免注销生效)
- dispatch `is_host_command` 补 install/uninstall;man.rs、cli-reference.md、README fork 清单第 12 项同步
- 实弹验收(真注册表):install → PATH 单条新增 + 全局解析 `mcp2cli --version` 通 → 重复 install 幂等(已存在报错,--force 覆盖;PATH 不重复注册)→ uninstall → 二进制/空目录删除、PATH 字节级还原(含尾 `;` 空段——首版 filter 吞尾空段,实弹抓到后修为"只摘匹配条目")

## 是否满足需求

满足:
- ✅ 装进系统用户应用目录(`%LOCALAPPDATA%\Programs\mcp2cli`,免管理员)
- ✅ PATH 注册自动(HKCU + WM_SETTINGCHANGE,新开终端即全局命令)
- ✅ 卸载完整(二进制 + 目录 + 自己的 PATH 条目,字节级还原)
- ✅ `link create` 语义不受影响,提示别名需在新位置重建


---
# ADR-0004:daemon 修复跨系统验证(vuln-db 靶)+ 部署归口

状态: 已完成
日期: 2026-12-03

## 需求

t45 派单(范围经确认 + 一处修订):验证 mcp2cli daemon 修复(7d5dbfd)+ 路由修复(579877d)的跨系统正确性,靶 = vuln-db(Linux 侧服务,Windows 远程消费)。验收三点:①Windows daemon 暖会话对拍;②Unix 侧 cfg 分面无回归;③结论落 ADR 含部署归口决策。边界:只测试不改部署。

## 进度状态

- 2026-11-30 范围确认 + 修订:验收点 1 的"根因级代证"改为 HTTP 形态的 Mcp-Session-Id 复用(vuln-db 为 stateless HTTP,无 open/close 状态动词;与 ida-mcp 的 session 绑定语义不同,避免误标)。
- 2026-11-30 三平台 e2e 全绿;CI 三跑暴露并修复 4 个真平台 bug(见"最终产物")。

## 最终产物

### 验收点 1:Windows 暖会话(vuln-db, 192.168.88.12:9100)

- 冷调 Mcp-Session-Id 逐进程轮转:`ef5ea0b3` → `55eb2911` → `c707f4f7`(三个独立 CLI 进程三个 session)
- daemon 起(vuln-db-64262b08c53313dd 管道)后暖调 session 稳定:`c707f4f7` ×2(两个独立 CLI 进程同一 session)
- search_rules 经 daemon 返回真实规则数据;stop 后冷调回落新 session(`a5f583b3`)

### 验收点 2:Unix 侧(实弹,非降级——两台真机)

- **lan-ubuntu**(x86_64, rust 1.98, 源码 v0.2.0 构建):daemon e2e **5/5**(1.88s)
- **lan-mac**(arm64, rust 1.97, 源码 v0.2.0 构建):daemon e2e **5/5**(2.67s)
- cfg(unix) 分面(daemon.sock/UnixStream/SIGTERM/flock)实弹无回归;`cargo zigbuild --target x86_64-unknown-linux-gnu --lib` 交叉编译面亦绿

### CI 首跑抓出的 4 个真平台 bug(全部已修)

1. `host.rs` `drop(_inherit_guard)` 缺 cfg(windows) 门 → Linux 交叉编译 E0425(2ceedb6)
2. macOS Unix socket 路径超长(104 字节上限,TMPDIR 嵌套溢出)→ socket 挪 OS 临时目录短名(f9bee4d,herdr-core 同款坑同款解)
3. Windows 打包缺 `.exe` 后缀 + Upload 步 PowerShell 炸 `\` 续行(f9bee4d,补 shell: bash)
4. session fixture 硬编码 `python`,Unix 机器 ENOENT → 按平台探测 python3(ade7eb6)
5. `macos-14` runner 标签被 GitHub 淘汰:mac job 三连在 runner 分配前取消(runner_id=0,steps 空),而 ci.yml 的 `macos-latest` 正常——改 `macos-latest` 后 mac job 正常跑(350320f)

### 发版:v0.2.0(GitHub Release,tag 于 ade7eb6;后因上游 crates.io/npm 已发 0.2.x,重编号为 v0.3.0 并砍掉上游发布 job)

- 5 目标矩阵:windows-x64(上游无,fork 主平台)/linux-x64-gnu/linux-x64-musl/mac-arm64(裁 aarch64-linux 两项与 mac-x64——用户定)
- npm 平台表同步(win-x64/linux-x64/darwin-arm64);install.sh 探测面同步

### 部署归口决策

- **归口 = `mcp2cli install` 形态**(--force 覆盖升级 + PATH 幂等,ADR-003 已实测),v0.3.0 release 资产为其供给二进制
- **切换已执行(2026-11-30,t45 收尾)**:install --force 落 0.2.0 到 `%LOCALAPPDATA%\Programs\mcp2cli`(用户 PATH 74/75 位)→ 旧 daemon 停 → cargo bin 手拷件保底验证后删除 → 新位 daemon(pid 52476,同名管道)→ ida-qihoo 暖会话实弹(open_idb asset.exe + 独立进程 idb_meta 见 9,735 函数)全链通过。归口闭环,手拷件退役;归口位随后随 v0.3.0 重装升级

## 是否满足需求

满足:
- ✅ Windows 暖会话对拍(HTTP 形态 session 复用,含语义边界说明)
- ✅ Unix 侧实弹(两台真机 5/5,未降级)
- ✅ 结论落 ADR + 部署归口(含退役时点归属)
- ✅ 边界遵守:cargo bin 位未动,只测不改部署(退役由 t45 在切换窗口执行)


---
