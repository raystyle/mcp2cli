#!/usr/bin/env node
/**
 * SessionEnd hook: incrementally mirror this session's transcript into
 * .claude/sessions/<id>.jsonl (append-only, byte-offset cursor; full rewrite
 * on size regression). No index; trace analysis reads the directory directly.
 *
 * Failures log to stderr (never block session end).
 *
 * Input (stdin JSON): { transcript_path, session_id, ... }
 */
import { appendFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(import.meta.dirname, "..", "..");
const SESSIONS = join(ROOT, ".claude", "sessions");

function main() {
  let raw = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (c) => { raw += c; });
  process.stdin.on("end", () => {
    try {
      const input = JSON.parse(raw);
      const src = input.transcript_path;
      const sid = input.session_id || "unknown";
      if (!src || !existsSync(src)) {
        console.error(`archive-session: transcript missing (${src || "no path"}), nothing archived`);
        process.exit(0);
      }
      mkdirSync(SESSIONS, { recursive: true });
      const dst = join(SESSIONS, `${sid}.jsonl`);
      const sourceSize = statSync(src).size;
      if (!existsSync(dst)) {
        writeFileSync(dst, readFileSync(src));
      } else {
        const archivedSize = statSync(dst).size;
        if (sourceSize === archivedSize) {
          // no new bytes
        } else if (sourceSize < archivedSize) {
          writeFileSync(dst, readFileSync(src)); // source reset (/clear)
        } else {
          appendFileSync(dst, readFileSync(src).subarray(archivedSize));
        }
      }
      process.exit(0);
    } catch (err) {
      console.error(`archive-session: ${err && err.message ? err.message : err}`);
      process.exit(0);
    }
  });
}
main();
