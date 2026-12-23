// Tests for CLI argument parsing and error messages

use std::process::Command;

#[test]
fn test_ping_without_arguments_shows_usage() {
    // Test that running without arguments shows usage with examples
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .output()
        .expect("Failed to run ping");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Usage:"),
        "Missing 'Usage:' in output: {}",
        stderr
    );
    assert!(
        stderr.contains("<host>"),
        "Missing example for host parameter"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn test_ping_with_host_only_works() {
    // Test that running with just a host works (uses defaults)
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(["127.0.0.1"])
        .output()
        .expect("Failed to run ping");

    assert!(output.status.success(), "Ping should succeed for localhost");
}

#[test]
fn test_ping_invalid_count_parameter() {
    // Test that invalid count shows proper error
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(["127.0.0.1", "not_a_number"])
        .output()
        .expect("Failed to run ping");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid count"),
        "Expected 'Invalid count' in output: {}",
        stderr
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn test_ping_invalid_timeout_parameter() {
    // Test that invalid timeout shows proper error
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(["127.0.0.1", "5", "not_a_number"])
        .output()
        .expect("Failed to run ping");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid timeout"),
        "Expected 'Invalid timeout' in output: {}",
        stderr
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn test_ping_zero_count_shows_error() {
    // Test that count of 0 shows error (should be > 0)
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(["127.0.0.1", "0"])
        .output()
        .expect("Failed to run ping");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid count"),
        "Expected 'Invalid count' in output: {}",
        stderr
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn test_help_flag_shows_usage() {
    // Test that --help flag alone shows usage on stdout and exits with code 0
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(["--help"])
        .output()
        .expect("Failed to run ping");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Usage:"),
        "Missing 'Usage:' in output: {}",
        stdout
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn test_help_flag_with_host_shows_usage() {
    // Test that --help flag after host shows usage on stdout and exits with code 0
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(["127.0.0.1", "--help"])
        .output()
        .expect("Failed to run ping");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Usage:"),
        "Missing 'Usage:' in output: {}",
        stdout
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn test_ping_with_negative_count_shows_error() {
    // Test that negative count shows error (should be > 0)
    let output = Command::new(env!("CARGO_BIN_EXE_ping"))
        .args(["127.0.0.1", "-5"])
        .output()
        .expect("Failed to run ping");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid count"),
        "Expected 'Invalid count' in output: {}",
        stderr
    );
    assert_eq!(output.status.code(), Some(1));
}
