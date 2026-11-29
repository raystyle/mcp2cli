#!/usr/bin/env node
/**
 * Stop hook: ADR 自动触发(体系 loop 件)。
 *
 * 回合结束时扫本会话近段用户消息里的"方向决定"信号(定谳/不要/应该改为/
 * 保持现状/以后一律…),若信号存在而 .ad_records/ 在信号之后没有任何文件
 * 更新 → exit 2 把提醒打回模型,强制走 /adr 起草流程(起草→用户确认→写入)。
 *
 * 防失控:stop_hook_active=true(已是续跑)一律放行;无信号放行;ADR 已
 * 更新过放行(mtime 对比)。永不因解析失败而拦(exit 0)。
 *
 * Input (stdin JSON): { stop_hook_active, transcript_path, ... }
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(import.meta.dirname, "..", "..");
const ADR_DIR = join(ROOT, ".ad_records");

// 方向决定信号(用户消息正文;宁缺勿滥——普通"继续/看看"不触发)
const SIGNAL_RE =
  /(定谳|不要[硬随同再]|应该改|改为|保持现状|以后一律|就这么定|方案[AB]$|统一用|不需要了|放弃|听你的.*(方案|路线))/;

// 系统注入前缀(非真实用户指令)
const NOISE_PREFIXES = ["<", "[Request", "[SYSTEM", "This session", "Base directory", "Stop hook", "The user sent", "Caveat:", "<command-", "<local-command"];

function main() {
  let raw = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (c) => { raw += c; });
  process.stdin.on("end", () => {
    try {
      const input = JSON.parse(raw);
      if (input.stop_hook_active === true) process.exit(0);
      const tp = input.transcript_path;
      if (!tp || !existsSync(tp)) process.exit(0);

      // 近段扫描:最后 400 行
      const lines = readFileSync(tp, "utf8").split("\n").slice(-400);
      let newestSignalTs = 0;
      let signalCount = 0;
      let lastSignalText = "";
      for (const line of lines) {
        let e;
        try { e = JSON.parse(line); } catch { continue; }
        if (e.type !== "user") continue;
        const c = e.message?.content;
        const txt = typeof c === "string"
          ? c
          : Array.isArray(c)
            ? c.filter((b) => b?.type === "text").map((b) => b.text).join(" ")
            : "";
        if (!txt) continue;
        if (NOISE_PREFIXES.some((p) => txt.startsWith(p))) continue;
        if (SIGNAL_RE.test(txt)) {
          signalCount += 1;
          lastSignalText = txt.slice(0, 160);
          const ts = e.timestamp ? Date.parse(e.timestamp) : 0;
          if (ts > newestSignalTs) newestSignalTs = ts;
        }
      }
      if (signalCount === 0) process.exit(0);

      // ADR 目录在信号之后有更新 → 已处理
      if (existsSync(ADR_DIR)) {
        for (const f of readdirSync(ADR_DIR)) {
          const p = join(ADR_DIR, f);
          if (statSync(p).mtimeMs > newestSignalTs) {
            process.exit(0); // 已有 ADR 落盘晚于信号
          }
        }
      }

      console.error(
        `adr-trigger: 检测到 ${signalCount} 条方向决定信号(最近:「${lastSignalText}」)但 .ad_records/ 无后续更新。` +
        `若这是需要留痕的方向裁定,走 /adr 起草(起草→用户确认→写入);若只是临时指示,回复说明即可。`,
      );
      process.exit(2);
    } catch (err) {
      console.error(`adr-trigger: ${err && err.message ? err.message : err}(放行)`);
      process.exit(0);
    }
  });
}
main();
