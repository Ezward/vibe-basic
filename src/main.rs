//! Entry point for the Vibe Basic interpreter.
//!
//! This module reads a BASIC source file, tokenizes it, parses it into an AST,
//! and executes it through the interpreter. The pipeline is:
//! source text -> Lexer (tokens) -> Parser (AST) -> Interpreter (execution).

mod ast;
mod builtins;
mod debugger;
mod eval;
mod expr;
mod interpreter;
mod token;

use std::env;
use std::fs;
use std::io::{self, BufReader};
use std::net::TcpListener;

/// Returns the version string for the application, derived from the Cargo package version.
fn version_string() -> String {
    format!("vibe-basic {}", env!("CARGO_PKG_VERSION"))
}

/// Result of parsing command-line arguments.
#[derive(Debug, PartialEq)]
enum ParsedArgs {
    /// User requested `--version` output.
    Version,
    /// User wants to run a BASIC program, optionally in debug mode.
    Run {
        filename: String,
        debug: bool,
        debug_port: Option<u16>,
        /// Seed for the random number generator (`--seed`), for reproducible runs.
        seed: Option<u64>,
        /// Spaces per TAB unit (`--tab-size`, default 1).
        tab_size: Option<usize>,
        /// Width at which TAB/SPC positions wrap (`--wrap-width`); defaults to
        /// the terminal width, or 65535 when stdout is not a terminal.
        wrap_width: Option<usize>,
    },
}

/// Parses command-line arguments (excluding the program name) into a `ParsedArgs` value.
/// Returns `Err` with a usage message if the arguments are invalid.
fn parse_args(args: &[String]) -> Result<ParsedArgs, String> {
    let usage = "Usage: vibe-basic [--version] [--seed <n>] [--tab-size <n>] [--wrap-width <n>] [--debug [--debug-port <port>]] <filename.bas>";
    let mut debug_mode = false;
    let mut debug_port: Option<u16> = None;
    let mut seed: Option<u64> = None;
    let mut tab_size: Option<usize> = None;
    let mut wrap_width: Option<usize> = None;
    let mut filename = None;
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        if arg == "--version" {
            return Ok(ParsedArgs::Version);
        } else if arg == "--debug" {
            debug_mode = true;
        } else if arg == "--debug-port" {
            i += 1;
            if i >= args.len() {
                return Err(format!("--debug-port requires a port number\n{}", usage));
            }
            debug_port = Some(
                args[i]
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port number: {}\n{}", args[i], usage))?,
            );
        } else if arg == "--seed" {
            i += 1;
            if i >= args.len() {
                return Err(format!("--seed requires a number\n{}", usage));
            }
            seed = Some(
                args[i]
                    .parse::<u64>()
                    .map_err(|_| format!("Invalid seed: {}\n{}", args[i], usage))?,
            );
        } else if arg == "--tab-size" || arg == "--wrap-width" {
            i += 1;
            let value = args
                .get(i)
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|&v| (1..=u16::MAX as usize).contains(&v))
                .ok_or_else(|| format!("{} requires a number from 1 to 65535\n{}", arg, usage))?;
            if arg == "--tab-size" {
                tab_size = Some(value);
            } else {
                wrap_width = Some(value);
            }
        } else if filename.is_none() {
            filename = Some(arg.clone());
        } else {
            return Err(usage.to_string());
        }
        i += 1;
    }

    if debug_port.is_some() && !debug_mode {
        return Err(format!("--debug-port requires --debug\n{}", usage));
    }

    match filename {
        Some(f) => Ok(ParsedArgs::Run {
            filename: f,
            debug: debug_mode,
            debug_port,
            seed,
            tab_size,
            wrap_width,
        }),
        None => Err(usage.to_string()),
    }
}

/// Interpreter settings taken from the command line.
struct PrintSettings {
    seed: Option<u64>,
    tab_size: usize,
    wrap_width: usize,
}

/// The wrap width to use when `--wrap-width` is not given: the terminal's
/// width if stdout is a terminal, otherwise 65535 (effectively no wrapping,
/// so piped output does not depend on the machine).
fn default_wrap_width() -> usize {
    terminal_size::terminal_size()
        .map(|(terminal_size::Width(w), _)| w as usize)
        .filter(|&w| w > 0)
        .unwrap_or(interpreter::DEFAULT_WRAP_WIDTH)
}

/// Creates an interpreter on the given streams and applies the command-line
/// settings (`--seed`, `--tab-size`, `--wrap-width`).
fn new_interpreter<R: io::BufRead, W: io::Write>(
    input: R,
    output: W,
    settings: &PrintSettings,
) -> interpreter::Interpreter<R, W> {
    let mut interp = interpreter::Interpreter::new(input, output);
    if let Some(s) = settings.seed {
        interp.set_seed(s);
    }
    interp.set_tab_size(settings.tab_size);
    interp.set_wrap_width(settings.wrap_width);
    interp
}

/// Runs the BASIC interpreter: reads the source file specified as a command-line
/// argument, tokenizes and parses it, then executes the resulting program.
/// With `--version`, prints the version and exits.
/// With `--seed <n>`, `RND` returns the same sequence on every run.
/// `--tab-size <n>` and `--wrap-width <n>` control PRINT's TAB and SPC.
/// With `--debug`, launches an interactive debugger instead.
/// With `--debug --debug-port <port>`, the debugger listens for a TCP connection
/// on the given port so that debug commands and output are exchanged over the
/// network, keeping the BASIC program's stdin/stdout free from debugger traffic.
///
/// All interpreter/debugger logic lives in this function so it can be tested
/// directly (it returns `Err` with a human-readable message for every
/// failure instead of calling `process::exit`); `main` is only a thin harness
/// that calls this and exits non-zero on error.
fn run(args: &[String]) -> Result<(), String> {
    match parse_args(args) {
        Ok(ParsedArgs::Version) => {
            println!("{}", version_string());
        }
        Ok(ParsedArgs::Run {
            filename,
            debug,
            debug_port,
            seed,
            tab_size,
            wrap_width,
        }) => {
            let settings = PrintSettings {
                seed,
                tab_size: tab_size.unwrap_or(1),
                wrap_width: wrap_width.unwrap_or_else(default_wrap_width),
            };
            let source =
                fs::read_to_string(&filename).map_err(|e| format!("Error reading file '{}': {}", filename, e))?;

            let tokens = token::Lexer::new(&source).tokenize();
            let source_lines: Vec<String> = source.lines().map(String::from).collect();
            let mut parser = ast::Parser::new(&tokens, source_lines);
            let program = parser.parse_program().map_err(|e| format!("Parse error: {}", e))?;

            let stdin = io::stdin();
            let stdout = io::stdout();

            if debug {
                if let Some(port) = debug_port {
                    // Remote debug mode: listen for a TCP connection on the specified port.
                    let listener = TcpListener::bind(format!("127.0.0.1:{}", port))
                        .map_err(|e| format!("Failed to bind to port {}: {}", port, e))?;
                    eprintln!("Debugger listening on 127.0.0.1:{}. Waiting for connection...", port);
                    let (stream, addr) = listener
                        .accept()
                        .map_err(|e| format!("Failed to accept connection: {}", e))?;
                    eprintln!("Debugger connected from {}", addr);
                    let read_stream = stream
                        .try_clone()
                        .map_err(|e| format!("Failed to clone TCP stream: {}", e))?;
                    let remote_input = Box::new(BufReader::new(read_stream));
                    let remote_output = Box::new(stream);
                    let interp = new_interpreter(stdin.lock(), stdout.lock(), &settings);
                    let mut dbg = debugger::Debugger::new_remote(interp, remote_input, remote_output);
                    dbg.run_repl(&program).map_err(|e| format!("Debugger error: {}", e))?;
                } else {
                    // Local debug mode: debugger uses stdin/stdout alongside the program.
                    let interp = new_interpreter(stdin.lock(), stdout.lock(), &settings);
                    let mut dbg = debugger::Debugger::new(interp);
                    dbg.run_repl(&program).map_err(|e| format!("Debugger error: {}", e))?;
                }
            } else {
                let mut interp = new_interpreter(stdin.lock(), stdout.lock(), &settings);
                interp.run(&program).map_err(|e| format!("Runtime error: {}", e))?;
            }
        }
        Err(msg) => {
            return Err(msg);
        }
    }
    Ok(())
}

/// Entry point: parse the process arguments, run the interpreter, and exit
/// non-zero (with the error on stderr) if `run` fails.
fn main() {
    let args: Vec<String> = env::args().collect();
    if let Err(msg) = run(&args[1..]) {
        eprintln!("{}", msg);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests that `--version` is recognized and returns `ParsedArgs::Version`.
    #[test]
    fn test_parse_args_version() {
        let args = vec!["--version".to_string()];
        assert_eq!(parse_args(&args), Ok(ParsedArgs::Version));
    }

    /// Tests that `--version` takes priority even when other arguments are present.
    #[test]
    fn test_parse_args_version_with_other_args() {
        let args = vec!["--version".to_string(), "file.bas".to_string()];
        assert_eq!(parse_args(&args), Ok(ParsedArgs::Version));
    }

    /// Tests that `--version` is recognized after `--debug`.
    #[test]
    fn test_parse_args_version_after_debug() {
        let args = vec!["--debug".to_string(), "--version".to_string()];
        assert_eq!(parse_args(&args), Ok(ParsedArgs::Version));
    }

    /// Tests that a filename alone produces a non-debug run.
    #[test]
    fn test_parse_args_filename_only() {
        let args = vec!["hello.bas".to_string()];
        assert_eq!(
            parse_args(&args),
            Ok(ParsedArgs::Run {
                filename: "hello.bas".to_string(),
                debug: false,
                debug_port: None,
                seed: None,
                tab_size: None,
                wrap_width: None,
            })
        );
    }

    /// Tests that `--debug` with a filename produces a debug run.
    #[test]
    fn test_parse_args_debug_mode() {
        let args = vec!["--debug".to_string(), "hello.bas".to_string()];
        assert_eq!(
            parse_args(&args),
            Ok(ParsedArgs::Run {
                filename: "hello.bas".to_string(),
                debug: true,
                debug_port: None,
                seed: None,
                tab_size: None,
                wrap_width: None,
            })
        );
    }

    /// Tests that `--debug` after the filename also works.
    #[test]
    fn test_parse_args_debug_after_filename() {
        let args = vec!["hello.bas".to_string(), "--debug".to_string()];
        assert_eq!(
            parse_args(&args),
            Ok(ParsedArgs::Run {
                filename: "hello.bas".to_string(),
                debug: true,
                debug_port: None,
                seed: None,
                tab_size: None,
                wrap_width: None,
            })
        );
    }

    /// Tests that no arguments produces an error.
    #[test]
    fn test_parse_args_no_args() {
        let args: Vec<String> = vec![];
        assert!(parse_args(&args).is_err());
    }

    /// Tests that multiple filenames produce an error.
    #[test]
    fn test_parse_args_multiple_filenames() {
        let args = vec!["a.bas".to_string(), "b.bas".to_string()];
        assert!(parse_args(&args).is_err());
    }

    /// Tests that the version string contains the package name and version from Cargo.toml.
    #[test]
    fn test_version_string() {
        let v = version_string();
        assert!(v.starts_with("vibe-basic "));
        assert_eq!(v, format!("vibe-basic {}", env!("CARGO_PKG_VERSION")));
    }

    /// Tests version string with a randomized check to ensure it's not empty.
    #[test]
    fn test_version_string_not_empty() {
        let v = version_string();
        assert!(!v.is_empty());
        // The version portion should contain at least one digit
        let version_part = v.strip_prefix("vibe-basic ").unwrap();
        assert!(version_part.chars().any(|c| c.is_ascii_digit()));
    }

    /// Tests that `--debug-port` is parsed correctly with `--debug`.
    #[test]
    fn test_parse_args_debug_port() {
        let args = vec![
            "--debug".to_string(),
            "--debug-port".to_string(),
            "9000".to_string(),
            "hello.bas".to_string(),
        ];
        assert_eq!(
            parse_args(&args),
            Ok(ParsedArgs::Run {
                filename: "hello.bas".to_string(),
                debug: true,
                debug_port: Some(9000),
                seed: None,
                tab_size: None,
                wrap_width: None,
            })
        );
    }

    /// Tests that `--debug-port` after the filename also works.
    #[test]
    fn test_parse_args_debug_port_after_filename() {
        let args = vec![
            "hello.bas".to_string(),
            "--debug".to_string(),
            "--debug-port".to_string(),
            "4567".to_string(),
        ];
        assert_eq!(
            parse_args(&args),
            Ok(ParsedArgs::Run {
                filename: "hello.bas".to_string(),
                debug: true,
                debug_port: Some(4567),
                seed: None,
                tab_size: None,
                wrap_width: None,
            })
        );
    }

    /// Tests that `--debug-port` without `--debug` is an error.
    #[test]
    fn test_parse_args_debug_port_without_debug() {
        let args = vec!["--debug-port".to_string(), "9000".to_string(), "hello.bas".to_string()];
        assert!(parse_args(&args).is_err());
    }

    /// Tests that `--debug-port` without a port number is an error.
    #[test]
    fn test_parse_args_debug_port_missing_value() {
        let args = vec!["--debug".to_string(), "--debug-port".to_string()];
        assert!(parse_args(&args).is_err());
    }

    /// Tests that `--debug-port` with an invalid port is an error.
    #[test]
    fn test_parse_args_debug_port_invalid() {
        let args = vec![
            "--debug".to_string(),
            "--debug-port".to_string(),
            "notanumber".to_string(),
            "hello.bas".to_string(),
        ];
        assert!(parse_args(&args).is_err());
    }

    /// Tests that `--debug-port` with a port exceeding u16 range is an error.
    #[test]
    fn test_parse_args_debug_port_out_of_range() {
        let args = vec![
            "--debug".to_string(),
            "--debug-port".to_string(),
            "99999".to_string(),
            "hello.bas".to_string(),
        ];
        assert!(parse_args(&args).is_err());
    }

    /// Tests that `run` returns the parse-error usage message instead of panicking or exiting,
    /// when the file argument is missing.
    #[test]
    fn test_run_no_file_returns_error() {
        let err = run(&[]).unwrap_err();
        assert!(err.starts_with("Usage: vibe-basic"));
    }

    /// Tests that `run` reports a file-read failure (with the file name) when the
    /// source file does not exist.
    #[test]
    fn test_run_missing_file_returns_error() {
        let missing = "definitely-not-a-real-file-1f4a9c2b.bas";
        let err = run(&[missing.to_string()]).unwrap_err();
        assert!(
            err.starts_with(&format!("Error reading file '{}':", missing)),
            "unexpected error: {err}"
        );
    }

    /// Tests that `run` reports a parse error (with "Parse error:" prefix) when the
    /// file exists but contains malformed BASIC.
    #[test]
    fn test_run_parse_error_returns_error() {
        let path = std::env::temp_dir().join(format!("vibe-basic-badparse-{}.bas", std::process::id()));
        std::fs::write(&path, "10 IF\n").expect("failed to write temp file");
        let result = run(&[path.to_string_lossy().to_string()]);
        let _ = std::fs::remove_file(&path);
        let err = result.unwrap_err();
        assert!(err.starts_with("Parse error:"), "unexpected error: {err}");
    }

    /// Tests that `run` reports a runtime error (with "Runtime error:" prefix) when a
    /// well-formed program raises an error at execution time (division by zero).
    #[test]
    fn test_run_runtime_error_returns_error() {
        let path = std::env::temp_dir().join(format!("vibe-basic-runtime-{}.bas", std::process::id()));
        std::fs::write(&path, "10 LET X = 1/0\n").expect("failed to write temp file");
        let result = run(&[path.to_string_lossy().to_string()]);
        let _ = std::fs::remove_file(&path);
        let err = result.unwrap_err();
        assert!(err.starts_with("Runtime error:"), "unexpected error: {err}");
    }

    /// Tests that `--seed <n>` is parsed into the run arguments.
    #[test]
    fn test_parse_args_seed() {
        let args: Vec<String> = ["--seed", "42", "file.bas"].iter().map(|s| s.to_string()).collect();
        assert_eq!(
            parse_args(&args),
            Ok(ParsedArgs::Run {
                filename: "file.bas".to_string(),
                debug: false,
                debug_port: None,
                seed: Some(42),
                tab_size: None,
                wrap_width: None,
            })
        );
    }

    /// Tests that `--seed` without a value is rejected.
    #[test]
    fn test_parse_args_seed_missing_value() {
        let args = vec!["--seed".to_string()];
        let err = parse_args(&args).unwrap_err();
        assert!(err.contains("--seed requires a number"), "got: {err}");
    }

    /// Tests that a non-numeric `--seed` value is rejected.
    #[test]
    fn test_parse_args_seed_invalid() {
        let args: Vec<String> = ["--seed", "abc", "file.bas"].iter().map(|s| s.to_string()).collect();
        let err = parse_args(&args).unwrap_err();
        assert!(err.contains("Invalid seed: abc"), "got: {err}");
    }

    /// Tests that `--tab-size` and `--wrap-width` are parsed into the run arguments.
    #[test]
    fn test_parse_args_tab_size_and_wrap_width() {
        let args: Vec<String> = ["--tab-size", "8", "--wrap-width", "132", "file.bas"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            parse_args(&args),
            Ok(ParsedArgs::Run {
                filename: "file.bas".to_string(),
                debug: false,
                debug_port: None,
                seed: None,
                tab_size: Some(8),
                wrap_width: Some(132),
            })
        );
    }

    /// Tests that missing, zero, non-numeric and too-large values are rejected.
    #[test]
    fn test_parse_args_tab_size_and_wrap_width_invalid() {
        for bad in [
            vec!["--tab-size"],
            vec!["--tab-size", "0", "f.bas"],
            vec!["--wrap-width", "abc", "f.bas"],
            vec!["--wrap-width", "65536", "f.bas"],
        ] {
            let args: Vec<String> = bad.iter().map(|s| s.to_string()).collect();
            let err = parse_args(&args).unwrap_err();
            assert!(err.contains("requires a number from 1 to 65535"), "{bad:?} gave: {err}");
        }
    }

    /// Tests that the default wrap width is never zero.
    #[test]
    fn test_default_wrap_width_is_positive() {
        assert!(default_wrap_width() > 0);
    }
}
