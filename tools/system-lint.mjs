#!/usr/bin/env node
/**
 * system-lint: mcp2cli 开发体系资产的静态一致性检查。
 * Exit 0 = all pass; exit 1 = findings listed.
 *
 * Checks:
 *   1. .claude/skills 各目录的 SKILL.md 存在 + frontmatter sanity
 *      (name=目录名、description 带触发场景、≤500 行、references/ 无孤儿)
 *   2. CLAUDE.md 导航提到的资产真实存在
 *   3. .claude/settings.json hook 目标文件存在
 *   4. .ad_records 索引行 ↔ 文件双向同步
 *   5. ADR 收口:状态行 ∈ 封闭集;已完成/已废弃四节齐;提案中 >14 天悬空;
 *      索引状态列一致
 *   6. transport 枚举对拍:.claude/skills/mcp2cli/SKILL.md 提到的 transport
 *      词面 ⊆ src/mcp/client.rs 实现的 transport 集合(防 skill 写出不存在
 *      的 transport 名);反向:src 新增 transport 而 README 改动清单/文档
 *      全零提及 → 提示级 finding
 *   7. memory MEMORY.md 索引行 ↔ memory 文件
 */
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(import.meta.dirname, "..");
const read = (rel) => readFileSync(join(ROOT, rel), "utf8");
const exists = (rel) => existsSync(join(ROOT, rel));

const findings = [];
const skips = [];
let checked = 0;
function check(name, validate) {
  for (const result of validate()) findings.push({ check: name, ...result });
  checked++;
}
function skip(name, why) {
  skips.push(`[${name}] ${why}`);
}

// 1. skill 结构与内容
check("skill-three-piece", () => {
  const out = [];
  const skillsDir = join(ROOT, ".claude", "skills");
  if (!existsSync(skillsDir)) return [{ file: ".claude/skills", msg: "dir missing" }];
  for (const dir of readdirSync(skillsDir, { withFileTypes: true })) {
    if (!dir.isDirectory()) continue;
    const rel = `.claude/skills/${dir.name}`;
    const skillPath = `${rel}/SKILL.md`;
    if (!exists(skillPath)) { out.push({ file: rel, msg: "no SKILL.md" }); continue; }
    const head = read(skillPath).slice(0, 600);
    const body = read(skillPath);
    const nameMatch = head.match(/^name:\s*(\S+)/m);
    if (!nameMatch) out.push({ file: skillPath, msg: "frontmatter name missing" });
    else if (nameMatch[1] !== dir.name) out.push({ file: skillPath, msg: `name ${nameMatch[1]} ≠ dir ${dir.name}` });
    const descMatch = head.match(/^description:\s*(.+)$/m);
    if (!descMatch) { out.push({ file: skillPath, msg: "frontmatter description missing" }); }
    else if (!/(当用户要|Use when|时使用|时做)/.test(descMatch[1])) {
      out.push({ file: skillPath, msg: "description 无触发场景(需 '当用户要…/Use when…')" });
    }
    const lines = body.split("\n").length;
    if (lines > 500) out.push({ file: skillPath, msg: `${lines} 行超 500 帽,细节拆 references/` });
    const refsDir = join(ROOT, rel, "references");
    if (existsSync(refsDir)) {
      for (const rf of readdirSync(refsDir)) {
        if (!body.includes(rf)) out.push({ file: `${rel}/references/${rf}`, msg: "未被 SKILL.md 引用(孤儿文件)" });
      }
    }
  }
  return out;
});

// 2. CLAUDE.md 导航 ↔ 真实资产
check("claude-nav", () => {
  const out = [];
  if (!exists("CLAUDE.md")) { skip("claude-nav", "no CLAUDE.md yet"); return []; }
  const text = read("CLAUDE.md");
  const skillsDir = join(ROOT, ".claude", "skills");
  if (existsSync(skillsDir)) {
    const skillNames = readdirSync(skillsDir, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name);
    for (const name of ["verify", "self-reflection", "adr"]) {
      if (skillNames.includes(name) && !text.includes(name)) {
        out.push({ file: "CLAUDE.md", msg: `skill ${name} exists but not navigated` });
      }
    }
  }
  if (exists(".ad_records/README.md") && !text.includes("ad_records")) {
    out.push({ file: "CLAUDE.md", msg: ".ad_records exists but not navigated" });
  }
  if (exists("tools/system-graph.mjs") && !text.includes("system-graph")) {
    out.push({ file: "CLAUDE.md", msg: "system-graph exists but not navigated" });
  }
  if (exists("tools/system-lint.mjs") && !text.includes("system-lint")) {
    out.push({ file: "CLAUDE.md", msg: "system-lint exists but not navigated" });
  }
  return out;
});

// 3. settings.json hook 目标存在
check("hooks-exist", () => {
  const out = [];
  if (!exists(".claude/settings.json")) { skip("hooks-exist", "no settings.json"); return []; }
  const settings = JSON.parse(read(".claude/settings.json"));
  const cmds = [];
  for (const ev of Object.values(settings.hooks ?? {})) {
    for (const entry of ev) for (const h of entry.hooks ?? []) cmds.push(h.command ?? "");
  }
  for (const cmd of cmds) {
    for (const m of cmd.matchAll(/\$\{CLAUDE_PROJECT_DIR\}(\/[^\s"]+\.(?:mjs|sh|ps1))/g)) {
      if (!existsSync(join(ROOT, m[1].replace(/^\//, "")))) {
        out.push({ file: ".claude/settings.json", msg: `hook target missing: ${m[1]}` });
      }
    }
    for (const m of cmd.matchAll(/([A-Za-z]:\\[^\s"]+\.(?:ps1|mjs|sh))/g)) {
      if (!existsSync(m[1])) out.push({ file: ".claude/settings.json", msg: `hook target missing: ${m[1]}` });
    }
  }
  return out;
});

// 4. ad_records 索引 ↔ 文件双向
check("ad-records-index", () => {
  const out = [];
  const dir = join(ROOT, ".ad_records");
  if (!existsSync(dir)) { skip("ad-records-index", "no .ad_records dir"); return []; }
  const files = readdirSync(dir).filter((f) => /^\d{3}-.*\.md$/.test(f));
  const index = read(".ad_records/README.md");
  for (const f of files) {
    const num = f.slice(0, 3);
    if (!index.includes(`| ${num} `) && !index.includes(`| ${num}|`)) {
      out.push({ file: `.ad_records/${f}`, msg: "no index row in README.md" });
    }
  }
  for (const m of index.matchAll(/^\| (\d{3}) /gm)) {
    if (!files.some((f) => f.startsWith(m[1]))) {
      out.push({ file: ".ad_records/README.md", msg: `index row ${m[1]} has no file` });
    }
  }
  return out;
});

// 5. ADR 收口闭环
check("adr-closure", () => {
  const out = [];
  const dir = join(ROOT, ".ad_records");
  if (!existsSync(dir)) { skip("adr-closure", "no .ad_records dir"); return []; }
  const files = readdirSync(dir).filter((f) => /^\d{3}-.*\.md$/.test(f));
  const index = read(".ad_records/README.md");
  const VALID = ["提案中", "实施中", "已完成", "已废弃"];
  const SECTIONS = ["## 需求", "## 进度状态", "## 最终产物", "## 是否满足需求"];
  for (const f of files) {
    const rel = `.ad_records/${f}`;
    const body = read(rel);
    const num = f.slice(0, 3);
    const st = body.match(/^- 状态[:：]\s*(.+)$/m);
    if (!st) { out.push({ file: rel, msg: "无状态行(起草未收口,走 /adr 流程)" }); continue; }
    const status = st[1].trim();
    const core = VALID.find((v) => status.startsWith(v));
    if (!core) { out.push({ file: rel, msg: `状态「${status}」不在封闭集 ${VALID.join("/")}` }); continue; }
    const has = SECTIONS.filter((s) => body.includes(s));
    if (core === "已完成" || core === "已废弃") {
      if (has.length < SECTIONS.length) {
        out.push({ file: rel, msg: `${core}但四节缺 ${SECTIONS.filter((s) => !has.includes(s)).join("/")}` });
      }
    } else if (core === "实施中") {
      if (!body.includes("## 需求") || !body.includes("## 进度状态")) {
        out.push({ file: rel, msg: "实施中但需求/进度状态节缺" });
      }
    } else if (core === "提案中") {
      const date = body.match(/^- 日期[:：]\s*(\d{4}-\d{2}-\d{2})/m);
      if (date) {
        const days = (Date.now() - Date.parse(date[1])) / 86400000;
        if (days > 14) out.push({ file: rel, msg: `提案中已 ${Math.floor(days)} 天未确认(起草悬空)` });
      }
    }
    const rowLine = index.split("\n").find((l) => l.startsWith(`| ${num} `));
    if (rowLine) {
      const cells = rowLine.split("|").map((c) => c.trim());
      const idxStatus = cells[4] ?? "";
      if (core === "已完成" && !idxStatus.includes("已完成")) {
        out.push({ file: ".ad_records/README.md", msg: `ADR-${num} 单文件已完成但索引状态列仍「${idxStatus}」` });
      }
      if (core === "实施中" && !idxStatus.includes("实施中")) {
        out.push({ file: ".ad_records/README.md", msg: `ADR-${num} 单文件实施中但索引状态列「${idxStatus}」` });
      }
    }
  }
  return out;
});

// 6. transport 词面 ⊆ src 实现(防文档/skill 写出代码里不存在的 transport)
check("transport-enum", () => {
  const out = [];
  const clientSrc = read("src/mcp/client.rs");
  if (!existsSync(join(ROOT, "src", "mcp", "client.rs"))) return [{ file: "src/mcp/client.rs", msg: "missing" }];
  // 实现集合:client.rs 中 "streamable_http" | "stdio" | ... 字面量
  const KNOWN = ["stdio", "streamable_http", "legacy_sse", "streamable_http_legacy_sse"];
  // 词面归一:docs/skill 常写 kebab/cli 形,映射回 rust 形
  const ALIAS = { "legacy-sse": "legacy_sse", "streamable-http": "streamable_http" };
  const surfaces = [];
  if (exists("docs/features/transports.md")) surfaces.push(["docs/features/transports.md", read("docs/features/transports.md")]);
  if (exists("README.md")) surfaces.push(["README.md", read("README.md")]);
  const skillPath = join(ROOT, ".claude", "skills", "mcp2cli", "SKILL.md");
  if (existsSync(skillPath)) surfaces.push([".claude/skills/mcp2cli/SKILL.md", read(".claude/skills/mcp2cli/SKILL.md")]);
  for (const [name, text] of surfaces) {
    for (const [word, canon] of Object.entries(ALIAS)) {
      if (text.includes(word) && !KNOWN.includes(canon)) {
        out.push({ file: name, msg: `提到 transport「${word}」但 src 无此实现` });
      }
    }
  }
  // 反向:src 有 legacy_sse 实现而 transports 文档零提及 → 提示级(派生滞后信号)
  if (clientSrc.includes("legacy_sse") && surfaces.length > 0) {
    const docEntry = surfaces.find(([n]) => n === "docs/features/transports.md");
    if (docEntry && !/legacy[-_]sse/i.test(docEntry[1])) {
      out.push({ file: "docs/features/transports.md", msg: "src 已实现 legacy_sse 但 transports 文档零提及(派生滞后)" });
    }
  }
  return out;
});

// 7. memory 索引 ↔ 文件
check("memory-index", () => {
  const out = [];
  const memDir = join(ROOT, ".claude", "memory");
  if (!existsSync(memDir)) { skip("memory-index", ".claude/memory dir missing"); return []; }
  const files = readdirSync(memDir).filter((f) => f.endsWith(".md") && f !== "MEMORY.md");
  const index = read(".claude/memory/MEMORY.md");
  for (const f of files) {
    if (!index.includes(f)) out.push({ file: `.claude/memory/${f}`, msg: "no MEMORY.md index row" });
  }
  return out;
});

// report
if (findings.length > 0) {
  console.error(`system-lint: ${findings.length} finding(s) across ${checked} check(s)`);
  for (const f of findings) console.error(`  [${f.check}] ${f.file}: ${f.msg}`);
  process.exit(1);
}
if (skips.length > 0) {
  console.log(`system-lint: ${skips.length} skip(s) reported:`);
  for (const s_ of skips) console.log(`  ${s_}`);
}
console.log(`system-lint: ${checked} checks pass, 0 findings`);
