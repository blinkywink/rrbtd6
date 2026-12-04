// agent.mjs: a small unattended agent loop on the plain Messages API (no Claude Code).
//
// Why: the Max plan's promotional API credit is refused for Claude Code in every form (`claude -p`
// and the Agent SDK both return "Credit balance is too low"), but the plain Messages API accepts it.
// So this runs the same kind of job (read the repo docs, take a queue chunk, edit, test, commit)
// with a handful of tools of its own.
//
//   node agent.mjs --prompt-file p.txt --model sonnet --max-usd 5 [--lane read]
//   env ANTHROPIC_API_KEY (never printed, never written)
//
// Prints one JSON line at the end: {result, total_cost_usd, num_turns, session_id, stop} (the shape
// claude_api_launch.ps1 already parses). Exit codes: 0 done, 3 billing refusal, 1 other error.
//
// Safety: file tools only inside the repo (never .git, never key files); the shell tool only runs
// allow-listed commands (git, cargo, sh tools/..., grep, ls, ...), no redirects except to /dev/null,
// no command substitution, no pushing/publishing/resetting.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import crypto from 'node:crypto';

const args = Object.fromEntries(process.argv.slice(2).reduce((a, x, i, all) => (x.startsWith('--') ? [...a, [x.slice(2), all[i + 1] && !all[i + 1].startsWith('--') ? all[i + 1] : true]] : a), []));
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const MODELS = { sonnet: 'claude-sonnet-5-5', haiku: 'claude-haiku-5-5', opus: 'claude-opus-5-5', fable: 'claude-fable-5-2' };
const model = MODELS[args.model] || args.model || MODELS.sonnet;
const maxUsd = parseFloat(args['max-usd'] || '5');
const maxTurns = parseInt(args['max-turns'] || '150', 10);
const key = process.env.ANTHROPIC_API_KEY;
if (!key) { console.error('ANTHROPIC_API_KEY missing'); process.exit(1); }
const userPrompt = args['prompt-file'] ? fs.readFileSync(args['prompt-file'], 'utf8') : String(args.prompt || '');
if (!userPrompt.trim()) { console.error('no prompt'); process.exit(1); }

// Conservative estimate (USD per million tokens). The real rates may be lower; the ledger errs high.
const PRICE = { in: 5, out: 25, cacheWrite: 6.25, cacheRead: 0.5 };
const cost = (u) => ((u.input_tokens || 0) * PRICE.in + (u.output_tokens || 0) * PRICE.out +
  (u.cache_creation_input_tokens || 0) * PRICE.cacheWrite + (u.cache_read_input_tokens || 0) * PRICE.cacheRead) / 1e6;

// ---------------------------------------------------------------- tools
const OUT_MAX = 9000;
const clip = (s) => (s.length > OUT_MAX ? s.slice(0, OUT_MAX / 2) + `\n...[${s.length - OUT_MAX} chars cut]...\n` + s.slice(-OUT_MAX / 2) : s);

function safePath(p) {
  const full = path.resolve(REPO, String(p || ''));
  const rel = path.relative(REPO, full);
  if (rel.startsWith('..') || path.isAbsolute(rel)) throw new Error('path outside the repo');
  const parts = rel.split(/[\\/]/);
  if (parts[0] === '.git' || /key\.dat|\.env|credentials/i.test(rel)) throw new Error('path not allowed');
  return full;
}

const ALLOW = new Set(['git', 'cargo', 'grep', 'ls', 'head', 'tail', 'wc', 'cat', 'sed', 'awk', 'find', 'sort', 'uniq', 'cut', 'tr', 'diff', 'echo', 'test', 'cd', 'python', 'python3', 'py', 'node', 'sh', 'bash', 'true', 'cp', 'mv', 'mkdir', 'touch', 'xargs']);
const GIT_DENY = /^git\s+(push|reset|clean|rebase|checkout\s+--|restore|stash\s+drop|branch\s+-[dD]|tag\s+-d|remote|config|filter-branch|gc|reflog\s+expire|update-ref|worktree)\b/;
const SH_OK = /^(sh|bash)\s+tools\/(check\.sh|checkpoint\.sh|rec\/compare\.sh|rec\/rec_diff\.py|rec\/gen_state_scenarios\.py)\b/;
function checkCommand(cmd) {
  if (/`|\$\(|<\(|>\(/.test(cmd)) throw new Error('command substitution is not allowed');
  const noRedir = cmd.replace(/2>&1/g, '').replace(/[0-9]?>>?\s*\/dev\/null/g, '');
  if (/[<>]/.test(noRedir)) throw new Error('redirects are not allowed (use the write_file/edit_file tools)');
  if (/\brm\b|\bcurl\b|\bwget\b|\bpowershell\b|\bsudo\b|\bssh\b|\bscp\b|\bpublish\b|\s-delete\b|\bkey\.dat\b|\.\.[\\/]/.test(cmd)) throw new Error('that command or path is not allowed');
  for (const raw of cmd.split(/&&|\|\||[|;\n]/).map((s) => s.trim()).filter(Boolean)) {
    // Leading VAR=value prefixes (RRBTD6_BASELINE=..., RRBTD6_WIND57=1) are allowed; check what follows.
    const seg = raw.replace(/^(?:[A-Za-z_][A-Za-z0-9_]*=\S*\s+)+/, '');
    if (/^[A-Za-z_][A-Za-z0-9_]*=/.test(seg)) throw new Error('plain variable assignments are not allowed');
    const first = seg.split(/\s+/)[0];
    if (!ALLOW.has(first)) throw new Error(`command not allowed: ${first}`);
    if (first === 'git' && GIT_DENY.test(seg)) throw new Error(`git subcommand not allowed: ${seg.slice(0, 40)}`);
    if ((first === 'sh' || first === 'bash') && !SH_OK.test(seg)) throw new Error('only sh tools/check.sh, checkpoint.sh, rec/compare.sh are allowed');
    if (['python', 'python3', 'py', 'node'].includes(first) && !/^(python3?|py|node)\s+(-I\s+)?tools\//.test(seg)) throw new Error('python/node only for scripts under tools/');
    if (['cp', 'mv', 'mkdir', 'touch'].includes(first) && /\s\/|\s[A-Za-z]:/.test(seg)) throw new Error('absolute paths are not allowed');
  }
}

function runShell(cmd, timeoutMs) {
  return new Promise((resolve) => {
    const bash = 'C:\\Program Files\\Git\\bin\\bash.exe';
    const p = spawn(bash, ['-c', cmd], { cwd: REPO, env: { RRBTD6_JOBS: '3', ...process.env, ANTHROPIC_API_KEY: '' } });
    let out = '';
    const add = (d) => { out += d; if (out.length > 400000) out = out.slice(-200000); };
    p.stdout.on('data', add); p.stderr.on('data', add);
    const t = setTimeout(() => { p.kill(); out += '\n[timed out]'; }, timeoutMs);
    p.on('close', (code) => { clearTimeout(t); resolve(`${clip(out)}\n[exit ${code}]`); });
    p.on('error', (e) => { clearTimeout(t); resolve(`spawn error: ${e.message}`); });
  });
}

const TOOLS = [
  { name: 'bash', description: 'Run an allow-listed shell command in the repo (Git Bash; git, cargo, grep, ls, head, tail, wc, sed -n, find, sh tools/check.sh, sh tools/rec/compare.sh, python tools/..). No redirects, no command substitution, no push/reset/rm. Output is cut to ~9k chars: use head/tail/grep -n.', input_schema: { type: 'object', properties: { command: { type: 'string' }, timeout_s: { type: 'number', description: 'default 120, max 900' } }, required: ['command'] } },
  { name: 'read_file', description: 'Read a text file in the repo with line numbers. Default 300 lines; use offset/limit for more.', input_schema: { type: 'object', properties: { path: { type: 'string' }, offset: { type: 'number', description: 'first line, 1-based' }, limit: { type: 'number' } }, required: ['path'] } },
  { name: 'write_file', description: 'Create or overwrite a file in the repo.', input_schema: { type: 'object', properties: { path: { type: 'string' }, content: { type: 'string' } }, required: ['path', 'content'] } },
  { name: 'edit_file', description: 'Replace old_text by new_text in a repo file; old_text must occur exactly once.', input_schema: { type: 'object', properties: { path: { type: 'string' }, old_text: { type: 'string' }, new_text: { type: 'string' } }, required: ['path', 'old_text', 'new_text'] } },
];

async function runTool(name, input) {
  try {
    if (name === 'bash') {
      checkCommand(String(input.command || ''));
      return await runShell(String(input.command), Math.min(900, Math.max(5, input.timeout_s || 120)) * 1000);
    }
    if (name === 'read_file') {
      const lines = fs.readFileSync(safePath(input.path), 'utf8').split('\n');
      const off = Math.max(1, input.offset || 1), lim = Math.min(1500, input.limit || 300);
      return clip(lines.slice(off - 1, off - 1 + lim).map((l, i) => `${off + i}\t${l.length > 600 ? l.slice(0, 600) + '...' : l}`).join('\n') + (off - 1 + lim < lines.length ? `\n[${lines.length} lines total]` : ''));
    }
    if (name === 'write_file') {
      const f = safePath(input.path); fs.mkdirSync(path.dirname(f), { recursive: true });
      fs.writeFileSync(f, String(input.content)); return `wrote ${input.path} (${String(input.content).length} chars)`;
    }
    if (name === 'edit_file') {
      const f = safePath(input.path); const t = fs.readFileSync(f, 'utf8'); const o = String(input.old_text);
      const n = o ? t.split(o).length - 1 : 0;
      if (n !== 1) return `edit refused: old_text occurs ${n} times (must be exactly once)`;
      fs.writeFileSync(f, t.replace(o, () => String(input.new_text))); return `edited ${input.path}`;
    }
    return `unknown tool ${name}`;
  } catch (e) { return `error: ${e.message}`; }
}

// ---------------------------------------------------------------- the loop
const SYSTEM = `You are an unattended coding agent working in the RustTD6 repository (${REPO}) on Windows. You have four tools: bash (allow-listed, Git Bash), read_file, write_file, edit_file. There is no human to ask: decide, do the work, verify it, commit with tools/checkpoint.sh (only your own paths), then stop with a short summary. Follow CLAUDE.md and docs/dev/HANDOFF.md as your first reads. Keep tool output small (head, tail, grep -n, line ranges). Put scratch scripts and files only under tools/_scratch/ (git-ignored), never elsewhere in the repo. Never revert, stash or commit other people's changes in the working tree. You cannot push or publish; do not try.`;

async function callApi(messages) {
  // Network failures ("fetch failed", resets, timeouts) are retried like 5xx: a blip used to end the
  // whole round before it could commit. Up to ~10 minutes of backoff in total.
  for (let attempt = 0; attempt < 10; attempt++) {
    let res, text;
    try {
      res = await fetch('https://api.anthropic.com/v1/messages', {
        method: 'POST',
        headers: { 'x-api-key': key, 'anthropic-version': '2023-06-01', 'content-type': 'application/json' },
        body: JSON.stringify({ model, max_tokens: 8192, system: [{ type: 'text', text: SYSTEM, cache_control: { type: 'ephemeral' } }], tools: TOOLS, messages }),
        signal: AbortSignal.timeout(600000),
      });
      text = await res.text();
    } catch (e) {
      await new Promise((r) => setTimeout(r, Math.min(120000, 5000 * 2 ** attempt)));
      continue;
    }
    if (res.ok) return JSON.parse(text);
    if (/credit balance|billing|spend limit|insufficient/i.test(text)) { const e = new Error('billing: ' + text.slice(0, 200)); e.billing = true; throw e; }
    if ([408, 429, 500, 502, 503, 504, 529].includes(res.status)) { await new Promise((r) => setTimeout(r, 4000 * (attempt + 1))); continue; }
    throw new Error(`API ${res.status}: ${text.slice(0, 300)}`);
  }
  throw new Error('API kept failing');
}

const sessionId = crypto.randomUUID();
const messages = [{ role: 'user', content: userPrompt }];
let total = 0, turns = 0, finalText = '', stop = 'end_turn';
try {
  while (true) {
    if (turns >= maxTurns) { stop = 'max_turns'; break; }
    if (total >= maxUsd) { stop = 'max_budget'; break; }
    const r = await callApi(messages);
    turns++; total += cost(r.usage || {});
    messages.push({ role: 'assistant', content: r.content });
    const uses = r.content.filter((b) => b.type === 'tool_use');
    finalText = r.content.filter((b) => b.type === 'text').map((b) => b.text).join('\n') || finalText;
    if (!uses.length) { stop = r.stop_reason || 'end_turn'; break; }
    const results = [];
    for (const u of uses) results.push({ type: 'tool_result', tool_use_id: u.id, content: await runTool(u.name, u.input || {}) });
    // cache the whole conversation so far: one breakpoint on the newest user turn
    for (const m of messages) if (Array.isArray(m.content)) for (const b of m.content) delete b.cache_control;
    results[results.length - 1].cache_control = { type: 'ephemeral' };
    messages.push({ role: 'user', content: results });
    const ctx = (r.usage?.input_tokens || 0) + (r.usage?.cache_read_input_tokens || 0) + (r.usage?.cache_creation_input_tokens || 0);
    if (ctx > 160000) { stop = 'context_full'; break; }
  }
  console.log(JSON.stringify({ result: finalText, total_cost_usd: total, num_turns: turns, session_id: sessionId, stop }));
} catch (e) {
  console.log(JSON.stringify({ result: String(e.message), total_cost_usd: total, num_turns: turns, session_id: sessionId, stop: e.billing ? 'billing' : 'error' }));
  process.exit(e.billing ? 3 : 1);
}
