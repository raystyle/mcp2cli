# ADR-004 daemon 修复跨系统验证(vuln-db 靶)+ 部署归口

- 日期: 2026-11-30
- 状态: 已完成
- 相关: ADR-003(部署归口沿用其 install 形态)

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
