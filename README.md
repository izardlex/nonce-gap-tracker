# nonce-gap-tracker

Reads a JSONL log of submitted transactions, groups entries per account and
reports the nonces that never landed. Std-only Rust: no crates, no async, no
build script.

## Quick start

```sh
cargo build --release
./target/release/nonce-gap-tracker txs.jsonl --address 0xabc
```

Exit code is 0 when the account is contiguous, 1 when a gap was found.

## Flags

| Flag | Default | What it does |
| --- | --- | --- |
| `<log.jsonl>` | required | Path to the JSONL transaction log |
| `--address <0x...>` | every account | Restrict the report to one account (case-insensitive) |
| `--json` | off | Print JSON instead of the text report |
| `-h`, `--help` | | Print usage and exit 0 |

## Input

One object per line. Only `address` and `nonce` are read; other keys are
ignored, and blank lines are skipped.

```json
{"address":"0xabc","nonce":3,"hash":"0x11"}
{"address":"0xabc","nonce":4,"hash":"0x22"}
{"address":"0xabc","nonce":6,"hash":"0x33"}
```

## Output

```text
0xabc: 3 txs, nonces 3..6
  gap 5..5 (1 missing)
```

With `--json`:

```json
{"accounts":[{"address":"0xabc","txs":3,"first":3,"last":6,"gaps":[{"from":5,"to":5}],"duplicates":[]}]}
```

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | No gaps, or nothing to report |
| 1 | At least one nonce gap |
| 2 | Bad flags or unreadable log |

`--address` only narrows which accounts are reported. Other accounts are
dropped before gap detection, so the exit codes above still apply unchanged.

## Tests

```sh
cargo test
```

Unit tests live inline in `src/parse.rs`, `src/tracker.rs` and `src/main.rs`;
they cover quoted nonces, duplicates, per-account grouping and the CLI exit
codes.
