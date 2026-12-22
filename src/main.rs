use ping::{ping, DEFAULT_TIMEOUT};
use std::time::Duration;

fn print_usage(program: &str) {
    println!("Usage: {} <host> [count] [timeout]", program);
    println!();
    println!("Arguments:");
    println!("  host         Target host (required)");
    println!("  count        Number of pings (default: 1)");
    println!("  timeout      Timeout per ping in seconds (default: 5)");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage(&args[0]);
        return;
    }

    let host = &args[1];

    // Parse count (default: 1)
    let count: u32 = match args.get(2) {
        Some(c) => match c.parse() {
            Ok(n) if n > 0 => n,
            _ => {
                eprintln!("Invalid count '{}'", c);
                print_usage(&args[0]);
                return;
            }
        },
        None => 1,
    };

    // Parse timeout (default: 5 seconds)
    let timeout_seconds = match args.get(3) {
        Some(t) => match t.parse() {
            Ok(s) if s > 0 => Duration::from_secs(s),
            _ => {
                eprintln!("Invalid timeout '{}'", t);
                print_usage(&args[0]);
                return;
            }
        },
        None => DEFAULT_TIMEOUT,
    };

    // Perform ping: exit 0 when something answered, 2 when nothing did, 1 on an error (like the system `ping`)
    match ping(host, count, timeout_seconds) {
        Ok(stats) if stats.received > 0 => std::process::exit(0),
        Ok(_) => std::process::exit(2),
        Err(e) => {
            eprintln!("ping: {}: {}", host, e);
            std::process::exit(1);
        }
    }
}
