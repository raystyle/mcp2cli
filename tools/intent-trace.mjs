#!/usr/bin/env node
/**
 * Intent trace: 从会话 transcript 重建每文件的修改轨迹。对每个 Edit/Write,
 * 捕获其前最近的用户 prompt(驱动改动的请求)与最近的 thinking(改动背后的
 * 计划),产出"这个文件为什么改、何时改、什么顺序"的时间线。
 *
 *   node tools/intent-trace.mjs <transcript.jsonl> [--limit N] [--file <路径片段>]
 *
 * 安全:transcript 是不可信输出——打印前剥终端控制序列(CSI/OSC,如 OSC 52
 * 剪贴板写)与控制字符。
 */
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

function textOf(content) {
  const result = { text: undefined, thinking: undefined, toolUses: [] };
  if (typeof content === "string") {
    result.text = content;
    return result;
  }
  if (!Array.isArray(content)) return result;
  for (const block of content) {
    if (block?.type === "text" && typeof block.text === "string") result.text = block.text;
    if (block?.type === "thinking") result.thinking = block.thinking ?? block.text;
    if (block?.type === "tool_use") result.toolUses.push({ name: block.name, input: block.input ?? {} });
  }
  return result;
}

const ESC_CH = String.fromCharCode(27);
const BEL_CH = String.fromCharCode(7);
const CSI_RE = new RegExp(`${ESC_CH}\\[[0-9;?]*[ -/]*[@-~]`, "g");
const OSC_RE = new RegExp(`${ESC_CH}\\][^${BEL_CH}${ESC_CH}]*(?:${BEL_CH}|${ESC_CH}\\\\)`, "g");
const CONTROL_RE = new RegExp(
  `[${String.fromCharCode(0)}-${String.fromCharCode(8)}${String.fromCharCode(11)}-${String.fromCharCode(31)}${String.fromCharCode(127)}]`,
  "g",
);

function compact(text, max = 220) {
  if (text === undefined) return undefined;
  const stripped = text.replaceAll(CSI_RE, "").replaceAll(OSC_RE, "");
  const cleaned = stripped.replace(CONTROL_RE, "").replaceAll(/\s+/g, " ").trim();
  return cleaned.length > max ? `${cleaned.slice(0, max)}…` : cleaned;
}

const FILE_TOOLS = new Set(["Edit", "Write", "MultiEdit", "NotebookEdit"]);

function traceIntent(transcriptJsonl) {
  const lines = transcriptJsonl.split("\n").filter((line) => line.length > 0);
  const events = [];
  let lastUserPrompt;
  let lastThinking;
  let turnIndex = 0;
  for (const line of lines) {
    let entry;
    try { entry = JSON.parse(line); } catch { continue; }
    if (entry.type === "user") {
      const { text } = textOf(entry.message?.content);
      if (text !== undefined && text.length > 0 && !text.startsWith("<")) {
        lastUserPrompt = text;
        turnIndex += 1;
      }
      continue;
    }
    if (entry.type !== "assistant") continue;
    const { thinking, toolUses } = textOf(entry.message?.content);
    if (thinking !== undefined && thinking.length > 0) lastThinking = thinking;
    for (const use of toolUses) {
      if (!FILE_TOOLS.has(use.name)) continue;
      const file = use.input.file_path ?? use.input.notebook_path;
      if (typeof file !== "string") continue;
      events.push({
        timestamp: entry.timestamp ?? "",
        kind: use.name === "Write" ? "write" : "edit",
        file: String(file).replaceAll("\\", "/"),
        tool: use.name,
        userPrompt: compact(lastUserPrompt) ?? "(no captured prompt)",
        intent: compact(lastThinking, 260) ?? "(no captured thinking)",
        turnIndex,
      });
    }
  }
  return events;
}

function traceByFile(events) {
  const map = new Map();
  for (const event of events) {
    const bucket = map.get(event.file);
    if (bucket === undefined) map.set(event.file, [event]);
    else bucket.push(event);
  }
  return [...map.values()].map((fileEvents) => {
    const first = fileEvents[0];
    const last = fileEvents[fileEvents.length - 1];
    return {
      file: first.file,
      edits: fileEvents.length,
      firstTimestamp: first.timestamp,
      lastTimestamp: last.timestamp,
      prompts: [...new Set(fileEvents.map((event) => event.userPrompt))],
      events: fileEvents,
    };
  });
}

function renderTrace(traces, opts = {}) {
  const sorted = [...traces].sort((a, b) => b.edits - a.edits);
  const selected = opts.limit !== undefined ? sorted.slice(0, opts.limit) : sorted;
  const lines = [
    `intent trace — ${traces.length} file(s), ${traces.reduce((sum, t) => sum + t.edits, 0)} file-events`,
  ];
  for (const trace of selected) {
    lines.push("");
    lines.push(`## ${trace.file} (${trace.edits} change(s))`);
    lines.push(`span: ${trace.firstTimestamp} → ${trace.lastTimestamp}`);
    for (const prompt of trace.prompts.slice(0, 5)) {
      lines.push(`- prompt: ${prompt}`);
    }
    if (trace.prompts.length > 5) lines.push(`- …and ${trace.prompts.length - 5} more prompt(s)`);
    for (const event of trace.events.slice(0, 8)) {
      lines.push(`  [${event.timestamp.slice(11, 19)}] ${event.kind} (${event.tool}) turn ${event.turnIndex}`);
      lines.push(`    intent: ${event.intent}`);
    }
    if (trace.events.length > 8) lines.push(`  …and ${trace.events.length - 8} more event(s)`);
  }
  return lines.join("\n");
}

function main(argv) {
  const input = argv.find((arg) => !arg.startsWith("--"));
  if (input === undefined) {
    console.error("usage: intent-trace <transcript.jsonl> [--limit N] [--file <substr>]");
    return 1;
  }
  const limitFlag = argv.indexOf("--limit");
  const limit = limitFlag !== -1 ? Number(argv[limitFlag + 1]) : undefined;
  const fileFlag = argv.indexOf("--file");
  const fileFilter = fileFlag !== -1 ? argv[fileFlag + 1] : undefined;
  const transcript = readFileSync(input, "utf8");
  const events = traceIntent(transcript);
  const traces = traceByFile(events).filter(
    (trace) => fileFilter === undefined || trace.file.includes(fileFilter.replaceAll("\\", "/")),
  );
  console.log(renderTrace(traces, limit !== undefined ? { limit } : {}));
  return 0;
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exit(main(process.argv.slice(2)));
}
