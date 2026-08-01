//! nonces: read a JSONL transaction log and flag nonce gaps per account.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: nonce-gap-tracker <log.jsonl> [--address <0x...>] [--json]");
        std::process::exit(2);
    }
    println!("reading {}", args[0]);
}
