use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use code_outline_pi_helper::{MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Service};
use serde_json::{Value, json};

fn main() {
    let Some((root, scale)) = parse_root_arg() else {
        eprintln!("usage: code-outline-pi-helper --root <workspace> [--scale]");
        std::process::exit(2);
    };
    let created = if scale {
        Service::new_scaled(root)
    } else {
        Service::new(root)
    };
    let mut service = match created {
        Ok(service) => service,
        Err(_) => {
            eprintln!("code-outline helper: invalid workspace root");
            std::process::exit(2);
        }
    };
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    loop {
        let mut line = Vec::with_capacity(4096);
        match read_bounded_line(&mut reader, &mut line) {
            Ok(false) => break,
            Ok(true) => {}
            Err(()) => {
                let response = json!({
                    "protocol": 1,
                    "id": null,
                    "ok": false,
                    "error": { "code": "request_too_large", "message": "request exceeds protocol limit" }
                });
                let _ = writeln!(writer, "{response}");
                let _ = writer.flush();
                break;
            }
        }
        let text = match std::str::from_utf8(&line) {
            Ok(text) => text.trim_end_matches(['\r', '\n']),
            Err(_) => {
                let _ = writeln!(
                    writer,
                    "{}",
                    json!({"protocol":1,"id":null,"ok":false,"error":{"code":"invalid_json","message":"request must be UTF-8"}})
                );
                let _ = writer.flush();
                continue;
            }
        };
        let response: Value = service.handle_line(text);
        let response_line = response.to_string();
        if response_line.len() > MAX_RESPONSE_BYTES {
            let _ = writeln!(
                writer,
                "{}",
                json!({"protocol":1,"id":null,"ok":false,"error":{"code":"response_too_large","message":"response exceeds protocol limit"}})
            );
            let _ = writer.flush();
            continue;
        }
        if writeln!(writer, "{response_line}")
            .and_then(|_| writer.flush())
            .is_err()
        {
            break;
        }
        if service.shutdown_requested() {
            break;
        }
    }
}

fn parse_root_arg() -> Option<(PathBuf, bool)> {
    let mut args = std::env::args_os().skip(1);
    let flag = args.next()?;
    let root = args.next()?;
    let scale = match args.next() {
        None => false,
        Some(flag) if flag == "--scale" => true,
        Some(_) => return None,
    };
    if flag != "--root" || args.next().is_some() {
        return None;
    }
    Some((PathBuf::from(root), scale))
}

fn read_bounded_line<R: BufRead>(reader: &mut R, output: &mut Vec<u8>) -> Result<bool, ()> {
    loop {
        let available = reader.fill_buf().map_err(|_| ())?;
        if available.is_empty() {
            return if output.is_empty() {
                Ok(false)
            } else {
                Ok(true)
            };
        }
        let newline = available.iter().position(|byte| *byte == b'\n');
        let count = newline.map_or(available.len(), |index| index + 1);
        if output.len().saturating_add(count) > MAX_REQUEST_BYTES {
            return Err(());
        }
        output.extend_from_slice(&available[..count]);
        reader.consume(count);
        if newline.is_some() {
            return Ok(true);
        }
    }
}
