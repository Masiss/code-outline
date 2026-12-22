// Independent Svelte syntax oracle: validates top-level region markers with an
// independent state machine and parses every <script> block with the local
// TypeScript compiler API (parse diagnostics only, no type checking).
import fs from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const ts = require('/home/masis/.local/share/zed/languages/typescript-language-server/node_modules/typescript/lib/typescript.js');

function regions(source) {
  const lower = source.toLowerCase();
  const out = [];
  let i = 0;
  while (i < source.length) {
    const lt = source.indexOf('<', i);
    if (lt < 0) break;
    if (source.startsWith('<!--', lt)) {
      const end = source.indexOf('-->', lt + 4);
      i = end < 0 ? source.length : end + 3;
      continue;
    }
    const m = /^<(script|style)(?=[\s>/])/i.exec(source.slice(lt));
    if (!m) { i = lt + 1; continue; }
    const tag = m[1].toLowerCase();
    const gt = source.indexOf('>', lt);
    if (gt < 0) throw new Error(`unclosed <${tag}> tag`);
    const closeRe = new RegExp(`</${tag}\\s*>`, 'ig');
    closeRe.lastIndex = gt + 1;
    const close = closeRe.exec(source);
    if (!close) throw new Error(`unclosed <${tag}> block`);
    out.push({ tag, openStart: lt, contentStart: gt + 1, contentEnd: close.index, closeEnd: close.index + close[0].length });
    i = close.index + close[0].length;
  }
  return out;
}

let failed = 0;
for (const file of process.argv.slice(2)) {
  const source = fs.readFileSync(file, 'utf8');
  const problems = [];
  let regs = [];
  try { regs = regions(source); } catch (e) { problems.push(String(e)); }
  for (const r of regs) {
    if (r.tag !== 'script') continue;
    const code = source.slice(r.contentStart, r.contentEnd);
    const kind = /lang\s*=\s*["']ts["']/i.test(source.slice(r.openStart, r.contentStart))
      ? ts.ScriptKind.TS : ts.ScriptKind.JS;
    const sf = ts.createSourceFile(file, code, ts.ScriptTarget.Latest, true, kind);
    for (const d of sf.parseDiagnostics ?? []) {
      problems.push(`script: ${ts.flattenDiagnosticMessageText(d.messageText, ' ')}`);
    }
  }
  if (problems.length === 0) console.log(`OK ${file}`);
  else { failed++; console.log(`FAIL ${file}`); for (const p of problems.slice(0, 5)) console.log(`  ${p}`); }
}
process.exit(failed === 0 ? 0 : 1);
