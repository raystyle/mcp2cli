//! End-to-end daemon tests: real binary, real daemon process, real IPC
//! (Unix socket on Unix, named pipe on Windows).
//!
//! The session fixture server (`tests/fixtures/session_fake_stdio.py`)
//! reports its own PID from its `whoami` tool, which proves connection
//! reuse at the level that matters: two CLI invocations routed through the
//! daemon talk to the *same server process*, while cold invocations each
//! spawn a fresh one.

use std::time::{Duration, Instant};

mod support;

use predicates::prelude::*;
use support::{TestFixture, mcp2cli_cmd};

const TIMEOUT: Duration = Duration::from_secs(30);

fn call_whoami(fixture: &TestFixture) -> String {
    let assert = mcp2cli_cmd(fixture)
        .arg("daemon-e2e")
        .arg("whoami")
        .timeout(TIMEOUT)
        .assert();
    let output = assert.get_output().clone();
    assert
        .success()
        .stdout(predicate::str::contains("server-pid: "));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn extract_pid(stdout: &str) -> String {
    let pid = stdout
        .lines()
        .find_map(|line| line.split_once("server-pid: ").map(|(_, pid)| pid.trim()))
        .unwrap_or_else(|| panic!("no server-pid in stdout:\n{stdout}"));
    pid.to_owned()
}

fn daemon_cmd(fixture: &TestFixture, sub: &str) -> assert_cmd::Command {
    let mut cmd = mcp2cli_cmd(fixture);
    cmd.arg("daemon").arg(sub);
    cmd
}

fn start_daemon(fixture: &TestFixture) {
    // Human format prints the detail lines (config/pid/ipc) when present —
    // the summary sentence only prints when lines is empty — so assert on
    // the detail line that proves a daemon was spawned.
    daemon_cmd(fixture, "start")
        .arg("daemon-e2e")
        .timeout(TIMEOUT)
        .assert()
        .success()
        .stdout(predicate::str::contains("pid: "));
}

fn stop_daemon(fixture: &TestFixture) {
    daemon_cmd(fixture, "stop")
        .arg("daemon-e2e")
        .timeout(TIMEOUT)
        .assert()
        .success()
        .stdout(predicate::str::contains("status: stopped"));
}

/// Run `daemon status --json` once and return its stdout.
fn status_json(fixture: &TestFixture) -> String {
    let output = daemon_cmd(fixture, "status")
        .arg("daemon-e2e")
        .arg("--json")
        .timeout(TIMEOUT)
        .assert()
        .success()
        .get_output()
        .clone();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Poll until the daemon status reaches the wanted state, or panic with
/// the last status output after `timeout`.
fn wait_for_status(fixture: &TestFixture, want_running: bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last;
    loop {
        last = status_json(fixture);
        let running = last.contains("\"status\": \"running\"");
        if running == want_running {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "daemon status never reached {}; last output:\n{}",
            if want_running { "running" } else { "stopped" },
            last
        );
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// The core e2e claim: with the daemon up, two separate CLI invocations
/// reach the same server process (same reported PID).
#[test]
fn daemon_start_reuses_one_server_process_across_cli_invocations() {
    let fixture = TestFixture::new();
    let _config_path = fixture.write_session_stdio_config("daemon-e2e", "session_fake_stdio.py");

    // Baseline sanity: cold invocations each spawn a fresh server process.
    let cold1 = call_whoami(&fixture);
    let cold2 = call_whoami(&fixture);
    let pid1 = extract_pid(&cold1);
    let pid2 = extract_pid(&cold2);
    assert_ne!(
        pid1, pid2,
        "cold invocations must hit fresh server processes (got {pid1} twice — fixture broken?)"
    );

    start_daemon(&fixture);
    wait_for_status(&fixture, true);

    let warm1 = call_whoami(&fixture);
    let warm2 = call_whoami(&fixture);
    let warm_pid1 = extract_pid(&warm1);
    let warm_pid2 = extract_pid(&warm2);
    assert_eq!(
        warm_pid1, warm_pid2,
        "daemon-routed invocations must reuse the same server process"
    );

    stop_daemon(&fixture);
    wait_for_status(&fixture, false);

    // After stop, invocations are cold again (fresh server each time) —
    // proves the daemon actually detached and did not leak a fallback.
    let post = call_whoami(&fixture);
    let post_pid = extract_pid(&post);
    assert_ne!(
        post_pid, warm_pid1,
        "after daemon stop a fresh server process must be spawned"
    );
}

/// daemon start is idempotent: a second start reports "already running"
/// and leaves the existing daemon (same server PID) intact.
#[test]
fn daemon_start_twice_reports_already_running_and_keeps_session() {
    let fixture = TestFixture::new();
    let _config_path = fixture.write_session_stdio_config("daemon-e2e", "session_fake_stdio.py");

    start_daemon(&fixture);
    wait_for_status(&fixture, true);

    // Second start must not spawn a second daemon: the JSON status field
    // distinguishes the two outcomes.
    let second = daemon_cmd(&fixture, "start")
        .arg("daemon-e2e")
        .arg("--json")
        .timeout(TIMEOUT)
        .assert()
        .success()
        .get_output()
        .clone();
    let second_stdout = String::from_utf8_lossy(&second.stdout).into_owned();
    assert!(
        second_stdout.contains("\"status\": \"already_running\""),
        "second start must report already_running; stdout:\n{second_stdout}"
    );

    let warm1 = call_whoami(&fixture);
    let warm2 = call_whoami(&fixture);
    assert_eq!(
        extract_pid(&warm1),
        extract_pid(&warm2),
        "session must survive a redundant daemon start"
    );

    stop_daemon(&fixture);
}

/// daemon stop with nothing running reports "not_running" (not an error).
#[test]
fn daemon_stop_when_not_running_reports_not_running() {
    let fixture = TestFixture::new();
    let _config_path = fixture.write_session_stdio_config("daemon-e2e", "session_fake_stdio.py");

    daemon_cmd(&fixture, "stop")
        .arg("daemon-e2e")
        .arg("--json")
        .timeout(TIMEOUT)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"not_running\""));
}

/// A stale PID file (dead daemon) is detected and cleaned up: status
/// reports "not running" and the next start succeeds.
#[test]
fn stale_pid_file_is_detected_and_cleaned_up() {
    let fixture = TestFixture::new();
    let _config_path = fixture.write_session_stdio_config("daemon-e2e", "session_fake_stdio.py");

    // Start a daemon, then kill its process with an uncatchable kill so it
    // leaves the PID file behind (no graceful cleanup path runs).
    start_daemon(&fixture);
    wait_for_status(&fixture, true);

    let pid = {
        let stdout = status_json(&fixture);
        stdout
            .split("\"pid\": ")
            .nth(1)
            .and_then(|rest| {
                rest.split([',', '}'])
                    .next()
                    .map(|pid| pid.trim().to_owned())
            })
            .unwrap_or_else(|| panic!("no pid in status output:\n{stdout}"))
    };

    // Hard-kill the daemon process. Windows: taskkill /F. Unix: kill -9.
    let kill = if cfg!(windows) {
        std::process::Command::new("taskkill")
            .args(["/PID", &pid, "/T", "/F"])
            .output()
    } else {
        std::process::Command::new("kill")
            .arg("-9")
            .arg(&pid)
            .output()
    };
    kill.expect("kill command should run");
    std::thread::sleep(Duration::from_millis(500));

    // Status must observe the dead daemon, clean up, and report not
    // running — without erroring on the leftover PID file.
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let stdout = status_json(&fixture);
        if stdout.contains("not_running") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "stale daemon was never reported not_running; last:\n{stdout}"
        );
        std::thread::sleep(Duration::from_millis(300));
    }

    // A fresh start must succeed after stale cleanup.
    start_daemon(&fixture);
    wait_for_status(&fixture, true);
    stop_daemon(&fixture);
}

/// Multiple sequential daemon clients (a burst of invocations) all reach
/// the same server process — proves the Windows pipe instance handoff
/// (create-next-before-serve) and the Unix accept loop both hold up.
#[test]
fn daemon_serves_a_burst_of_sequential_clients() {
    let fixture = TestFixture::new();
    let _config_path = fixture.write_session_stdio_config("daemon-e2e", "session_fake_stdio.py");

    start_daemon(&fixture);
    wait_for_status(&fixture, true);

    let first = call_whoami(&fixture);
    let expected = extract_pid(&first);
    for i in 0..5 {
        let out = call_whoami(&fixture);
        assert_eq!(
            extract_pid(&out),
            expected,
            "burst client {i} hit a different server process"
        );
    }

    stop_daemon(&fixture);
}
