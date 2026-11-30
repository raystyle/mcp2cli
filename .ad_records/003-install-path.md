# ADR-003 mcp2cli 系统级安装(install + PATH 注册)

- 日期: 2026-11-30
- 状态: 已完成
- 相关: 无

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
