# ADR-003 mcp2cli 系统级安装(install + PATH 注册)

- 日期: 2026-11-30
- 状态: 提案中
- 相关: 无

## 需求

用户原话:"mcp2cli 应该有 install 目录可以安装到系统用户应用目录 还要加入 PATH"、"mcp2cli 应该是系统全局命令"——mcp2cli 需要 `install` 能力:把二进制装进用户应用目录并注册 PATH,成为系统全局命令;对应应有卸载。

现有 `link create` 只在二进制所在目录建别名,不覆盖"装到系统位置"的需求。

## 进度状态

- 2026-11-30 提案起草,待用户确认方案细节(见"是否满足需求"节末的待定项)。

## 最终产物

(待实施)

## 是否满足需求

(待收口)

待用户确认的方案细节:
1. 安装位置:Windows 用 `%LOCALAPPDATA%\Programs\mcp2cli\`(对齐 herdr-core/VSCode 用户级安装惯例)还是 `%LOCALAPPDATA%\mcp2cli\`?Unix 用 `~/.local/bin`?
2. PATH 注册方式:Windows 走用户注册表 `HKCU\Environment`(setx,无需管理员)还是只提示用户?Unix 依赖 `~/.local/bin` 已在发行版默认 PATH?
3. 命令形态:`mcp2cli install`(自装自身)还是 `mcp2cli install --target <dir>`?
4. 与 `link create` 的关系:install 后别名重建是否自动做?
