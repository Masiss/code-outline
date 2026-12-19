import { readFile as loadFile } from "node:fs";
import "side-effect";
import defaults, * as extras from "lib";
export const config = {name: "demo", retries: 3, ...defaults, ready: true,};
export function normalize(value) { return value; }
export async function fetchConfig(path) {
    const raw = await loadFile(path, "utf8");
    return JSON.parse(raw);
}
export class Client extends Base {
    run(value) {
        return value;
    }
}
const load = async (path) => await loadFile(path, "utf8");
const square = (x) => x * x;
const factory = function (seed) { return seed + 1; };
const Ctor = class extends Base { make() { return 1; } };
for (const entry of items) {
    if (entry && entry.enabled) {
        process({entry, ...config});
    } else {
        continue;
    }
}
const pattern = /ab+c/gi;

export const from = 1;
export function pick(from, of) {
  const as = {from: from, of: of, as: 2};
  return as.from + as.of;
}
