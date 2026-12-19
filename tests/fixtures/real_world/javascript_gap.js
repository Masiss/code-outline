import { readFile } from "node:fs";
export const config = {name: "demo", retries: 3, ...defaults};
const load = async (path = "config.json") => await readFile(path, "utf8");
const value = config?.name ?? "unknown";
const {name, ...rest} = config;
