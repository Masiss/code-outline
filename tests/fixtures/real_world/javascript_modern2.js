const config = { nested: { value: 1 }, name: "demo" };
const value = config?.nested?.value ?? 0;
const { nested: { value: renamed = 2 }, ...rest } = config;
const { name: label = "fallback" } = config;
function greet(name = "world", ...parts) { return name + parts.length; }
function pick({ text: out = "x" }, [first, ...tail]) { return out + first + tail.length; }
const arrow = (item) => item?.value ?? 0;
const total = greet(config?.name ?? "anon", 1, 2) + pick({ text: "a" }, [1, 2]);
