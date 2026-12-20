const config = {name: "demo", retries: 3, ...defaults};
const load = async (path = "config.json") => await readFile(path, "utf8");
const value = config?.name ?? "unknown";
const {name, ...rest} = config;
const [first, ...tail] = items;
function f({a, b = 2}, [c]) { return a + b + c; }
