// End-to-end tests: they run the compiled binary and check what the user sees.

use std::process::{Command, Output};

fn run_ping(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(args)
        .output()
        .expect("Failed to run ping")
}

#[test]
fn test_two_pings_to_localhost_are_answered() {
    let output = run_ping(&["127.0.0.1", "2", "2"]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("2 packets transmitted, 2 packets received"),
        "Missing the summary in stdout: {}",
        stdout
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn test_no_answer_exits_with_2() {
    // 192.0.2.1 is reserved for documentation (RFC 5737): it never answers
    let output = run_ping(&["192.0.2.1", "1", "1"]);

    // a sandbox without external network refuses the send, so there is no timeout to check
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("Operation not permitted") {
        eprintln!("skipped: external network is blocked here");
        return;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Request timeout for icmp_seq 0"),
        "Missing the timeout in stdout: {}\nstderr: {}",
        stdout,
        stderr
    );
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn test_unknown_host_exits_with_1() {
    // .invalid never resolves (RFC 2606)
    let output = run_ping(&["host.invalid", "1", "1"]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ping: host.invalid"),
        "Missing the host in stderr: {}",
        stderr
    );
    assert_eq!(output.status.code(), Some(1));
}
