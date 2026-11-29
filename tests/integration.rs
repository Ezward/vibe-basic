//! Integration test that loads a real `.bas` file from disk and runs it through
//! the actual compiled CLI, the same way a user would. This exercises the full
//! `main()` path (file read -> lexer -> parser -> interpreter) end-to-end, which
//! the in-module unit tests (which feed inline source strings) do not.
//!
//! The `.bas` file ends with a STOP statement: in non-debug mode the
//! interpreter halts there, prints "Break in line 60" to stderr, and exits
//! cleanly, having preserved all program state from the statements that ran
//! before it. A second test drives the same pipeline in `--debug` mode by
//! piping a debugger command script into stdin, and a third test exercises the
//! `--debug --debug-port` remote mode by connecting a real TCP client to the
//! listener the binary spawns.

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::Duration;

const BASIC_FILE: &str = "examples/integration-test.bas";
const DEBUG_BASIC_FILE: &str = "examples/integration-debug.bas";
const DEBUG_COMMANDS_FILE: &str = "examples/integration-debug.cmds";
const REMOTE_DEBUG_BASIC_FILE: &str = "examples/integration-remote-debug.bas";

/// Path to the CLI binary under test. Cargo sets `CARGO_BIN_EXE_<name>` for
/// integration tests, which works with any target-directory layout.
fn binary_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_vibe-basic"))
}

/// Run the integration `.bas` file through the real CLI in non-debug mode and
/// assert the STOP halts execution at line 60, reporting the break on stderr.
#[test]
fn integration_test_bas_file() {
    let output = Command::new(binary_path())
        .arg(BASIC_FILE)
        .output()
        .expect("failed to launch the vibe-basic binary");

    assert!(
        output.status.success(),
        "expected a clean exit, got {:?}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    // The STOP is the last statement (line 60); non-debug execution halts there
    // and reports the break on stderr.
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Break in line 60"),
        "expected 'Break in line 60' on stderr, got:\n{stderr}"
    );
}

/// Writes a string to a uniquely-named temp `.bas` file (unique per test via the
/// `name` tag, since integration tests run in parallel within one process) and
/// returns its path.
fn write_temp_bas(name: &str, contents: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("vibe-basic-integration-{}-{}.bas", std::process::id(), name));
    std::fs::write(&path, contents).expect("failed to write temp .bas file");
    path
}

/// Run the CLI against a nonexistent file: it must exit non-zero and report a
/// file-read error on stderr (exercising main()'s error-exit harness).
#[test]
fn integration_missing_file_exits_nonzero() {
    let missing = "no-such-file-for-integration-test-9f2b7a.bas";
    let output = Command::new(binary_path())
        .arg(missing)
        .output()
        .expect("failed to launch the vibe-basic binary");

    assert!(
        !output.status.success(),
        "expected a non-zero exit for a missing file, got {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Error reading file"),
        "expected a file-read error on stderr, got:\n{stderr}"
    );
}

/// Run the CLI against a file with malformed BASIC: it must exit non-zero and
/// report a parse error on stderr.
#[test]
fn integration_parse_error_exits_nonzero() {
    let path = write_temp_bas("parse", "10 IF\n");
    let output = Command::new(binary_path())
        .arg(&path)
        .output()
        .expect("failed to launch the vibe-basic binary");
    let _ = std::fs::remove_file(&path);

    assert!(
        !output.status.success(),
        "expected a non-zero exit for a parse error, got {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Parse error"),
        "expected a parse error on stderr, got:\n{stderr}"
    );
}

/// Run the CLI against a program that raises a runtime error (division by zero):
/// it must exit non-zero and report a runtime error on stderr.
#[test]
fn integration_runtime_error_exits_nonzero() {
    let path = write_temp_bas("runtime", "10 LET X = 1/0\n");
    let output = Command::new(binary_path())
        .arg(&path)
        .output()
        .expect("failed to launch the vibe-basic binary");
    let _ = std::fs::remove_file(&path);

    assert!(
        !output.status.success(),
        "expected a non-zero exit for a runtime error, got {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Runtime error"),
        "expected a runtime error on stderr, got:\n{stderr}"
    );
}

/// Run the CLI with `--version`: it must exit cleanly and print the version string
/// (exercising the `ParsedArgs::Version` arm of `run`).
#[test]
fn integration_version_flag_prints_version() {
    let output = Command::new(binary_path())
        .arg("--version")
        .output()
        .expect("failed to launch the vibe-basic binary");

    assert!(
        output.status.success(),
        "expected a clean exit for --version, got {:?}",
        output.status
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.starts_with("vibe-basic "),
        "expected a 'vibe-basic <version>' string, got:\n{stdout}"
    );
}

/// Run the debug-mode integration program through the real CLI in `--debug` mode,
/// piping a script of debugger commands from disk into stdin. This exercises the
/// `main()` debug branch and the full interactive debugger REPL (RUN/STOP break,
/// PRINT/LET inspection, GOTO jump, and a program INPUT fed from the command
/// stream) end-to-end, which the non-debug integration test cannot reach.
#[test]
fn integration_test_debug_bas_file() {
    let commands = std::fs::read_to_string(DEBUG_COMMANDS_FILE)
        .unwrap_or_else(|e| panic!("failed to read {DEBUG_COMMANDS_FILE}: {e}"));

    let mut child = Command::new(binary_path())
        .arg("--debug")
        .arg(DEBUG_BASIC_FILE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to launch the vibe-basic binary");

    // Feed the debugger command script, then close stdin (EOF) so the REPL
    // terminates deterministically even if the last command is not QUIT.
    {
        let stdin = child.stdin.as_mut().expect("stdin not piped");
        stdin
            .write_all(commands.as_bytes())
            .expect("failed to write debug commands");
    }
    let output = child.wait_with_output().expect("failed to wait on debugger process");

    assert!(
        output.status.success(),
        "expected a clean exit, got {:?}\nstdout: {}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    // In local debug mode all debugger output (prompts, messages) goes to stdout.
    let stdout = String::from_utf8_lossy(&output.stdout);
    // The STOP at line 40 halts execution and is reported at the break point.
    assert!(
        stdout.contains("Break in line 40"),
        "expected 'Break in line 40' in output:\n{stdout}"
    );
    // The debugger's PRINT X inspected the preserved state (X = 40).
    assert!(
        stdout.contains("40"),
        "expected inspected variable X=40 in output:\n{stdout}"
    );
    // After resuming past the STOP, the program ran to completion.
    assert!(
        stdout.contains("Program finished."),
        "expected 'Program finished.' in output:\n{stdout}"
    );
}

/// Run the remote-debug integration program through the real CLI in
/// `--debug --debug-port <port>` mode. The binary binds a TCP listener and
/// exchanges the debugger REPL over the connection, while the BASIC program's
/// own `PRINT` still goes to the child's stdout. This exercises the remote
/// `main()` branch (port binding, accepting a connection, cloning the stream,
/// and running the REPL with remote I/O) end-to-end.
#[test]
fn integration_test_remote_debug_bas_file() {
    // Reserve an ephemeral port and immediately drop the listener so the
    // spawned binary can bind it.
    let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind a test port");
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let mut child = Command::new(binary_path())
        .arg("--debug")
        .arg("--debug-port")
        .arg(port.to_string())
        .arg(REMOTE_DEBUG_BASIC_FILE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to launch the vibe-basic binary");

    // Wait until the child reports that it is listening before connecting.
    // Connecting earlier races the child's bind: on Linux a connect to an
    // unbound local port in the ephemeral range can occasionally connect the
    // socket to itself, leaving the child blocked in accept() forever.
    let mut stderr_reader = std::io::BufReader::new(child.stderr.take().unwrap());
    let mut stderr_text = String::new();
    loop {
        let mut line = String::new();
        let n = std::io::BufRead::read_line(&mut stderr_reader, &mut line).expect("failed to read child stderr");
        stderr_text.push_str(&line);
        if line.contains("Debugger listening") {
            break;
        }
        if n == 0 {
            child.kill().ok();
            panic!("debugger exited before listening on port {port}\nstderr: {stderr_text}");
        }
    }
    // Drain the rest of stderr in the background so the child never blocks on it.
    let stderr_thread = std::thread::spawn(move || {
        let mut rest = String::new();
        let _ = std::io::Read::read_to_string(&mut stderr_reader, &mut rest);
        rest
    });
    let mut stdout_pipe = child.stdout.take().unwrap();
    let stdout_thread = std::thread::spawn(move || {
        let mut out = String::new();
        let _ = std::io::Read::read_to_string(&mut stdout_pipe, &mut out);
        out
    });

    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("could not connect to remote debugger");
    assert_ne!(
        stream.local_addr().unwrap(),
        stream.peer_addr().unwrap(),
        "TCP stream connected to itself"
    );
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("failed to set read timeout");

    // Drive the remote debugger: RUN to completion, then QUIT.
    stream
        .write_all(b"RUN\nQUIT\n")
        .expect("failed to send remote debug commands");

    // Read the debugger output until the child closes the connection.
    let mut response = String::new();
    let _ = std::io::Read::read_to_string(&mut stream, &mut response);
    drop(stream);

    // Never wait forever: kill the child if it has not exited within 30s.
    drop(child.stdin.take());
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().expect("failed to poll remote debug process") {
            break status;
        }
        if std::time::Instant::now() >= deadline {
            child.kill().ok();
            child.wait().ok();
            panic!(
                "remote debug process did not exit within 30s\nTCP response: {response}\nstderr: {stderr_text}{}",
                stderr_thread.join().unwrap_or_default()
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    stderr_text.push_str(&stderr_thread.join().unwrap());
    let stdout = stdout_thread.join().unwrap();

    assert!(
        status.success(),
        "expected a clean exit, got {status:?}\nstderr: {stderr_text}"
    );

    // The program's own PRINT goes to the child's stdout (not the TCP stream).
    assert!(
        stdout.contains("VALUE: 7"),
        "expected program output 'VALUE: 7' on stdout, got:\n{stdout}"
    );

    // The debugger status messages go to the child's stderr.
    let stderr = &stderr_text;
    assert!(
        stderr.contains("Debugger listening"),
        "expected a 'Debugger listening' message on stderr, got:\n{stderr}"
    );

    // The debugger REPL flows over the TCP connection, not the child's stdout.
    assert!(
        response.contains("Program finished."),
        "expected 'Program finished.' over TCP, got:\n{response}"
    );
    assert!(
        response.contains("[DBG"),
        "expected debugger prompt over TCP, got:\n{response}"
    );
    // Confirm the program output did NOT leak onto the debug stream.
    assert!(
        !response.contains("VALUE:"),
        "program output leaked onto the debug TCP stream:\n{response}"
    );
}

/// Runs `examples/tab_demo.bas` with each combination of `--tab-size` and
/// `--wrap-width` and compares stdout with the saved output in
/// `tests/tab_demo_expected/`. stdout is a pipe here, so without
/// `--wrap-width` the wrap width is the non-terminal default (65535).
/// Run with `BLESS=1` to regenerate the expected files.
#[test]
fn integration_tab_demo_print_settings() {
    let cases: &[(&[&str], &str)] = &[
        (&[], "default.txt"),
        (&["--tab-size", "8"], "tab_size_8.txt"),
        (&["--wrap-width", "40"], "wrap_width_40.txt"),
        (
            &["--tab-size", "8", "--wrap-width", "40"],
            "tab_size_8_wrap_width_40.txt",
        ),
    ];
    let expected_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tab_demo_expected");
    let bless = std::env::var_os("BLESS").is_some();

    for (args, expected_file) in cases {
        let output = Command::new(binary_path())
            .args(*args)
            .arg("examples/tab_demo.bas")
            .output()
            .expect("failed to launch the vibe-basic binary");
        assert!(
            output.status.success(),
            "{args:?}: expected a clean exit\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let actual = String::from_utf8_lossy(&output.stdout);
        let path = expected_dir.join(expected_file);
        if bless {
            std::fs::write(&path, actual.as_bytes()).unwrap();
            continue;
        }
        let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        assert_eq!(actual, expected, "{args:?}: output differs from {}", path.display());
    }
}
