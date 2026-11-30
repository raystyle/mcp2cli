#!/usr/bin/env node
/**
 * system-graph: 体系全局依赖图(loop 的 graph 面)。
 *
 *   node tools/system-graph.mjs deps [路径]   # 反向依赖:改这个文件,哪些面要同步
 *   node tools/system-graph.mjs health        # 全图健康:每条边两侧是否同步
 *
 * 边的定义(事实源 → 派生物):改了事实源,派生物必须回看。
 * mtime 对照 + NOISE 窗口(同会话秒级差不算滞后)。
 */
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(import.meta.dirname, "..");

/**
 * 依赖边表:改了 [src],要看 [dst](dst 记录或派生自 src 的内容)。
 * 本仓事实源分两族:
 *   1. src/ 源码 → 用户可见面(docs / man / config.example)——行为契约边
 *   2. 体系资产 → 体系资产(README / skills / ADR)——开发体系闭环边
 */
const EDGES = [
  // ── 行为契约边:src 是事实源,文档必须回声 ──
  { src: "src/mcp/client.rs", dst: "docs/features/transports.md", why: "transport 实现 → transports 文档;daemon 路由/会话管理类改动不触发此边(另见 src/runtime→daemon-mode.md)", ignore: "mtime 噪音:client.rs 同时承载 transport 与 daemon 路由两域,后者改动不应要求 transports 文档回看" },
  { src: "src/config/mod.rs", dst: "docs/reference/config-reference.md", why: "config 字段 → 配置参考" },
  { src: "src/config/mod.rs", dst: "config.example.yaml", why: "config 字段 → 示例配置" },
  { src: "src/cli/mod.rs", dst: "docs/reference/cli-reference.md", why: "CLI 面 → 命令行参考" },
  { src: "src/cli/mod.rs", dst: "src/man.rs", why: "CLI 面 → man 页" },
  { src: "src/man.rs", dst: "docs/reference/cli-reference.md", why: "man 正本 → cli 参考双正本之一" },
  { src: "src/telemetry.rs", dst: "docs/telemetry-collection.md", why: "遥测行为 → 遥测文档", ignore: "遥测对外行为(默认关/开关/OPTLP 形态)已同步;滞后信号均来自测试代码重构,非行为面" },
  { src: "src/runtime", dst: "docs/features/daemon-mode.md", why: "daemon 运行时 → daemon 文档(daemon.rs 改动);host.rs 的 install/uninstall 类改动属 cli-reference 面", ignore: "mtime 噪音:src 边源是目录粒度,host.rs(host 命令面,属 cli-reference)比 daemon.rs 新时误报;daemon.rs 行为变更时按 deps 反查" },
  { src: "src/output", dst: "docs/features/output-formats.md", why: "输出格式实现 → 文档" },
  { src: "src/app", dst: "docs/features/discovery-driven-cli.md", why: "命令生成 → 文档(flag 默认值语义等)" },
  { src: "src/auth", dst: "docs/features/authentication.md", why: "OAuth/bearer → 认证文档", ignore: "mtime 噪音:本仓 auth 文档滞后信号均来自 cfg 门/测试导入等非行为改动;认证行为变更时按 deps 反查同步" },
  { src: "src/dispatch", dst: "docs/features/branded-cli.md", why: "argv[0] 路由 → 品牌 CLI 文档" },
  // ── fork 差异边:fork 改动清单必须回声 fork 实际 diff ──
  { src: "src", dst: "README.md", why: "fork 改动清单(文末表)回声源码差异" },
  { src: "src/telemetry.rs", dst: "README.md", why: "遥测默认值变更 → fork 清单第 6 项" },
  // ── 开发体系闭环边 ──
  { src: ".claude/rules/mcp2cli-fork.md", dst: ".claude/skills", why: "规则晋级落点 = skill 纪律节" },
  { src: ".ad_records", dst: ".claude/skills/adr", why: "ADR 格式演进回写 skill 模板", ignore: "格式无演进;一致性由 system-lint adr-closure 把关,此边冗余" },
  { src: "tools/system-lint.mjs", dst: ".claude/README.md", why: "lint 检查面变更 → 资产分工总纲" },
  { src: "tools/system-graph.mjs", dst: ".claude/README.md", why: "边表变更 → 资产分工总纲", ignore: "边表内容增删不改工具接口/用法,总纲只记模式与语义;接口变更时人工同步" },
];

function gitTime(rel) {
  try {
    const out = execFileSync("git", ["log", "-1", "--format=%ct", "--", rel], { cwd: ROOT, encoding: "utf8" }).trim();
    return out ? Number(out) * 1000 : 0;
  } catch {
    return 0;
  }
}

function mtimeOf(rel) {
  const p = join(ROOT, rel);
  if (!existsSync(p)) return 0;
  const st = statSync(p);
  if (!st.isDirectory()) return st.mtimeMs;
  let newest = st.mtimeMs;
  const walk = (d) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      const full = join(d, e.name);
      if (e.isDirectory()) walk(full);
      else {
        const m = statSync(full).mtimeMs;
        if (m > newest) newest = m;
      }
    }
  };
  walk(p);
  return newest;
}

function main() {
  const mode = process.argv[2] ?? "health";
  const target = process.argv[3];

  if (mode === "deps") {
    if (!target) { console.error("usage: system-graph deps <路径片段>"); process.exit(1); }
    const hits = EDGES.filter((e) => e.src.includes(target) || e.dst.includes(target));
    if (hits.length === 0) { console.log(`无依赖边涉及 ${target}`); return; }
    console.log(`依赖边(改一侧要看另一侧)涉及「${target}」:`);
    for (const e of hits) {
      const srcT = mtimeOf(e.src), dstT = mtimeOf(e.dst);
      const stale = srcT > dstT ? "  ← DST 可能滞后(检查是否要同步)" : "";
      console.log(`  ${e.src}  →  ${e.dst}  (${e.why})${stale}`);
    }
    return;
  }

  if (mode !== "health") { console.error(`unknown mode: ${mode}(health|deps)`); process.exit(1); }

  console.log("体系依赖图 health(边数 " + EDGES.length + "):");
  let staleCount = 0, ignored = 0;
  for (const e of EDGES) {
    if (e.ignore) { ignored += 1; console.log(`  IG  ${e.src} → ${e.dst}  (${e.why};裁定:${e.ignore})`); continue; }
    const srcT = mtimeOf(e.src), dstT = mtimeOf(e.dst);
    if (!srcT || !dstT) { console.log(`  ? ${e.src} → ${e.dst}(${e.why})—— 侧缺失`); continue; }
    const NOISE_MS = 10 * 60 * 1000;
    const ok = dstT >= srcT - NOISE_MS;
    if (!ok) staleCount += 1;
    console.log(`  ${ok ? "OK " : "STALE"}  ${e.src} → ${e.dst}  (${e.why})`);
  }
  const tail = staleCount === 0 ? "\n全图同步:0 未裁定 STALE" : `\n${staleCount} 条边 STALE 未裁定——逐条处理(同步派生物,或 ignore 带理由归档裁定)`;
  console.log(tail + (ignored ? `(另 ${ignored} 条已裁定忽略)` : ""));
  if (staleCount > 0) process.exit(1);
}

main();
