//! Process/host observation helpers for qualification receipts.

pub fn read_key_values(path: &str, keys: &[&str]) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        for key in keys {
            if let Some(rest) = line.strip_prefix(key)
                && let Some(value) = rest.strip_prefix(':').or_else(|| rest.strip_prefix(' '))
            {
                out.push(((*key).to_owned(), value.trim().to_owned()));
                break;
            }
        }
    }
    out
}

pub fn print_process_state(prefix: &str) {
    let status = read_key_values(
        "/proc/self/status",
        &[
            "VmPeak",
            "VmSize",
            "VmRSS",
            "RssAnon",
            "RssFile",
            "VmHWM",
            "Cpus_allowed_list",
        ],
    );
    for (key, value) in status {
        println!("{prefix}.{key}={value}");
    }
    let smaps = read_key_values(
        "/proc/self/smaps_rollup",
        &[
            "Rss",
            "Pss",
            "Pss_Anon",
            "Private_Clean",
            "Private_Dirty",
            "Swap",
        ],
    );
    for (key, value) in smaps {
        println!("{prefix}.{key}={value}");
    }
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn median(samples: &[u64]) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

pub fn samples_csv(samples: &[u64]) -> String {
    samples
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

pub fn percentile(sorted: &[u64], numerator: usize, denominator: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let index = ((sorted.len() - 1) * numerator) / denominator;
    sorted[index]
}

pub fn print_u64_samples(prefix: &str, samples: &[u64]) {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    println!("{prefix}.count={}", samples.len());
    println!("{prefix}.min_ns={}", sorted.first().copied().unwrap_or(0));
    println!("{prefix}.p50_ns={}", percentile(&sorted, 50, 100));
    println!("{prefix}.p95_ns={}", percentile(&sorted, 95, 100));
    println!("{prefix}.max_ns={}", sorted.last().copied().unwrap_or(0));
    println!("{prefix}.samples_ns={}", samples_csv(samples));
}

use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Args {
    values: BTreeMap<String, String>,
}

impl Args {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        let mut index = 0usize;
        while index < args.len() {
            let key = args[index]
                .strip_prefix("--")
                .ok_or_else(|| format!("expected --key value argument, got '{}'", args[index]))?;
            let value = args
                .get(index + 1)
                .ok_or_else(|| format!("missing value for --{key}"))?;
            values.insert(key.to_owned(), value.clone());
            index += 2;
        }
        Ok(Self { values })
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub fn required(&self, key: &str) -> Result<&str, String> {
        self.get(key)
            .ok_or_else(|| format!("missing required argument --{key}"))
    }

    pub fn usize_or(&self, key: &str, default: usize) -> Result<usize, String> {
        match self.get(key) {
            None => Ok(default),
            Some(value) => value
                .parse::<usize>()
                .map_err(|_| format!("invalid --{key} value '{value}'")),
        }
    }

    pub fn bool_or(&self, key: &str, default: bool) -> Result<bool, String> {
        match self.get(key) {
            None => Ok(default),
            Some("true" | "1" | "yes") => Ok(true),
            Some("false" | "0" | "no") => Ok(false),
            Some(value) => Err(format!("invalid boolean --{key}={value}")),
        }
    }
}
