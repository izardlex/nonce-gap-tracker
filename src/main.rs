//! nonces: read a JSONL transaction log and flag nonce gaps per account.

mod parse;
mod tracker;

use std::io::Write;

const USAGE: &str = "usage: nonce-gap-tracker <log.jsonl> [--address <0x...>] [--json]";

struct Options {
    path: String,
    address: Option<String>,
    json: bool,
}

impl Options {
    fn parse(args: &[String]) -> Result<Option<Options>, String> {
        let mut path = None;
        let mut address = None;
        let mut json = false;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "-h" | "--help" => return Ok(None),
                "--json" => json = true,
                "--address" => {
                    i += 1;
                    let value = args.get(i).ok_or("--address needs a value")?;
                    address = Some(value.clone());
                }
                other if other.starts_with('-') => {
                    return Err(format!("unknown flag {}", other))
                }
                other => {
                    if path.is_some() {
                        return Err("only one log path is accepted".to_string());
                    }
                    path = Some(other.to_string());
                }
            }
            i += 1;
        }
        let path = path.ok_or("missing log path")?;
        Ok(Some(Options { path, address, json }))
    }
}

fn render_text(report: &tracker::AddressReport, out: &mut impl Write) {
    let _ = writeln!(
        out,
        "{}: {} txs, nonces {}..{}",
        report.address, report.tx_count, report.first_nonce, report.last_nonce
    );
    for gap in &report.gaps {
        let _ = writeln!(
            out,
            "  gap {}..{} ({} missing)",
            gap.from,
            gap.to,
            gap.missing()
        );
    }
    for nonce in &report.duplicates {
        let _ = writeln!(out, "  duplicate nonce {}", nonce);
    }
}

fn render_json(reports: &[tracker::AddressReport]) -> String {
    let mut out = String::from("{\"accounts\":[");
    for (i, report) in reports.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"address\":\"{}\",\"txs\":{},\"first\":{},\"last\":{},\"gaps\":[",
            report.address, report.tx_count, report.first_nonce, report.last_nonce
        ));
        for (j, gap) in report.gaps.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&format!("{{\"from\":{},\"to\":{}}}", gap.from, gap.to));
        }
        out.push_str("],\"duplicates\":[");
        for (j, nonce) in report.duplicates.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&nonce.to_string());
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

pub fn run(args: &[String], out: &mut impl Write) -> i32 {
    let opts = match Options::parse(args) {
        Ok(Some(opts)) => opts,
        Ok(None) => {
            let _ = writeln!(out, "{}", USAGE);
            return 0;
        }
        Err(msg) => {
            let _ = writeln!(out, "error: {}\n{}", msg, USAGE);
            return 2;
        }
    };

    let text = match std::fs::read_to_string(&opts.path) {
        Ok(text) => text,
        Err(err) => {
            let _ = writeln!(out, "error: cannot read {}: {}", opts.path, err);
            return 2;
        }
    };

    let mut records = Vec::new();
    for (line_no, parsed) in parse::parse_log(&text) {
        match parsed {
            Ok(record) => records.push(record),
            Err(err) => {
                let _ = writeln!(out, "warn: line {}: {}", line_no, err);
            }
        }
    }

    if let Some(address) = &opts.address {
        records.retain(|record| record.address.eq_ignore_ascii_case(address));
    }

    let reports = tracker::build_reports(&records);
    if reports.is_empty() {
        let _ = writeln!(out, "no records");
        return 0;
    }

    if opts.json {
        let _ = writeln!(out, "{}", render_json(&reports));
    } else {
        for report in &reports {
            render_text(report, out);
        }
    }

    let gap_total: usize = reports.iter().map(|report| report.gaps.len()).sum();
    if gap_total > 0 {
        1
    } else {
        0
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = std::io::stdout();
    let code = run(&args, &mut stdout);
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn log_file(name: &str, body: &str) -> PathBuf {
        let path = std::env::temp_dir().join(name);
        fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn gap_exits_one() {
        let path = log_file(
            "nonces_cli_gap.jsonl",
            "{\"address\":\"0xabc\",\"nonce\":3}\n{\"address\":\"0xabc\",\"nonce\":5}\n",
        );
        let mut out = Vec::new();
        let code = run(&[path.to_string_lossy().into_owned()], &mut out);
        let text = String::from_utf8(out).unwrap();
        assert_eq!(code, 1);
        assert!(text.contains("gap 4..4 (1 missing)"), "{}", text);
        fs::remove_file(path).ok();
    }

    #[test]
    fn clean_log_exits_zero() {
        let path = log_file(
            "nonces_cli_clean.jsonl",
            "{\"address\":\"0xabc\",\"nonce\":1}\n{\"address\":\"0xabc\",\"nonce\":2}\n",
        );
        let mut out = Vec::new();
        let code = run(&[path.to_string_lossy().into_owned(), "--json".to_string()], &mut out);
        let text = String::from_utf8(out).unwrap();
        assert_eq!(code, 0);
        assert!(text.contains("\"gaps\":[]"), "{}", text);
        fs::remove_file(path).ok();
    }

    #[test]
    fn missing_path_exits_two() {
        let mut out = Vec::new();
        assert_eq!(run(&[], &mut out), 2);
    }

    #[test]
    fn address_filter_ignores_other_accounts() {
        let path = log_file(
            "nonces_cli_filter.jsonl",
            "{\"address\":\"0xabc\",\"nonce\":1}\n{\"address\":\"0xdef\",\"nonce\":1}\n{\"address\":\"0xdef\",\"nonce\":9}\n",
        );
        let mut out = Vec::new();
        let code = run(
            &[
                path.to_string_lossy().into_owned(),
                "--address".to_string(),
                "0xdef".to_string(),
            ],
            &mut out,
        );
        let text = String::from_utf8(out).unwrap();
        assert_eq!(code, 1);
        assert!(!text.contains("0xabc"), "{}", text);
        fs::remove_file(path).ok();
    }
}
