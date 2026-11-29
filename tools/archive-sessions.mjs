#!/usr/bin/env node
/**
 * 手动/批式会话归档:把 ~/.claude/projects/<本项目>/ 的全部 transcript 增量镜像
 * 到 .claude/sessions/(byte-offset cursor,与 SessionEnd hook 同契约)。
 * 用途:SessionEnd hook 首轮补漏 + 会话进行中随时取分析输入。
 *   node tools/archive-sessions.mjs            # 全量增量归档
 *   node tools/archive-sessions.mjs --list     # 只列状态
 */
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const HOME = process.env.USERPROFILE ?? process.env.HOME;
const PROJ = join(HOME, ".claude", "projects", "D--repos-mcp2cli");
const DEST = join(process.cwd(), ".claude", "sessions");

function main() {
  const listOnly = process.argv.includes("--list");
  if (!existsSync(PROJ)) { console.error(`no project dir: ${PROJ}`); process.exit(1); }
  mkdirSync(DEST, { recursive: true });
  const rows = [];
  for (const f of readdirSync(PROJ)) {
    if (!f.endsWith(".jsonl")) continue;
    const src = join(PROJ, f);
    const sid = f.replace(/\.jsonl$/, "");
    const dst = join(DEST, `${sid}.jsonl`);
    const srcSize = statSync(src).size;
    let archived = 0, action = "";
    if (!existsSync(dst)) {
      if (!listOnly) { copyFileSync(src, dst); }
      archived = srcSize; action = "full-copy";
    } else {
      const dstSize = statSync(dst).size;
      archived = dstSize;
      if (srcSize > dstSize) {
        if (!listOnly) appendFileSync(dst, readFileSync(src).subarray(dstSize));
        action = `+${srcSize - dstSize}B`;
        archived = srcSize;
      } else if (srcSize < dstSize) {
        if (!listOnly) copyFileSync(src, dst);
        action = "reset->recopy";
        archived = srcSize;
      } else action = "up-to-date";
    }
    rows.push({ sid, srcSize, archived, action });
  }
  for (const r of rows) {
    console.log(`${listOnly ? r.action : r.action.padEnd(14)} ${r.sid}  src=${(r.srcSize / 1048576).toFixed(1)}MB`);
  }
  if (!listOnly) console.log(`\n${rows.length} transcript(s) archived to .claude/sessions/`);
}
main();
