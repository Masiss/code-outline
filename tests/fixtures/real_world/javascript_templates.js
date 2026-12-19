import { readFile } from "node:fs";
export const config = {name: "demo", retries: 3, ...defaults};
const load = async (path) => await readFile(path, "utf8");
for (const entry of items) {
  console.log(`${entry}: ${config.name}`);
}
const summary = `head ${entry} mid ${config.name} tail`;
const nested = `outer ${`inner ${entry}`} end`;
const complex = `brace ${config.retries + {seed: 1}.seed} end`;
const plain = `just text`;
function wrap(value) { return `[${value}]`; }
