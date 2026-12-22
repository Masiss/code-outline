// Independent Vue SFC syntax oracle using the local @vue/compiler-sfc.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const sfcPath = '/home/masis/deepseek-harness/node_modules/.bun/@vue+compiler-sfc@3.5.42/node_modules/@vue/compiler-sfc';
const sfc = require(sfcPath);
let failed = 0;
for (const file of process.argv.slice(2)) {
  const source = fs.readFileSync(file, 'utf8');
  const { descriptor, errors } = sfc.parse(source, { filename: file });
  const problems = [...errors.map(String)];
  if (descriptor.template) {
    try {
      const res = sfc.compileTemplate({ source: descriptor.template.content, filename: file, id: 'oracle' });
      problems.push(...res.errors.map(String));
    } catch (e) { problems.push(String(e)); }
  }
  if (descriptor.script || descriptor.scriptSetup) {
    try {
      sfc.compileScript(descriptor, { id: 'oracle' });
    } catch (e) { problems.push(String(e)); }
  }
  for (const style of descriptor.styles) {
    try {
      const res = sfc.compileStyle({ source: style.content, filename: file, id: 'data-v-oracle' });
      problems.push(...res.errors.map(String));
    } catch (e) { problems.push(String(e)); }
  }
  if (problems.length === 0) {
    console.log(`OK ${file}`);
  } else {
    failed++;
    console.log(`FAIL ${file}`);
    for (const p of problems.slice(0, 5)) console.log(`  ${p}`);
  }
}
process.exit(failed === 0 ? 0 : 1);
