//! Integration tests that run the "BASIC Computer Games" corpus
//! (<https://github.com/GReaperEx/bcg>, 102 Creative Computing games from
//! David Ahl's 1978 book) through the real CLI.
//!
//! The corpus is not vendored into this repository. On first use it is fetched
//! at a pinned commit into Cargo's integration-test temp directory
//! (`target/tmp/bcg-<commit>`); set `BCG_DIR` to use an existing checkout
//! instead (e.g. when offline).
//!
//! Three checks are made:
//!
//! 1. **Parse** — every program loads under `--debug` (then `QUIT`), except the
//!    known failures in [`KNOWN_PARSE_FAILURES`].
//! 2. **Seeded smoke run** — every program runs with `--seed` and a fixed
//!    script of answers on stdin. A run passes if it finishes, runs out of
//!    scripted input ("Input past end"), or is still going at the time limit.
//!    Any other runtime error must be listed in [`EXPECTED_RUNTIME_ERRORS`];
//!    those are bugs in the 1978 programs themselves, triggered by the junk
//!    answers, which MS-BASIC would also stop on.
//! 3. **Golden output** — a few programs are run with a seed and a scripted
//!    game, and their stdout is compared byte-for-byte with
//!    `tests/bcg_expected/<name>.txt`. Run with `BLESS=1` to regenerate those
//!    files after an intentional output change, and review the diff.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

const BCG_REPO: &str = "https://github.com/GReaperEx/bcg";
const BCG_COMMIT: &str = "0b8c587db7611cec0501ec2faad29d57c620730c";
const BCG_PROGRAM_COUNT: usize = 102;

/// RNG seed used for every seeded run, so results are reproducible.
const SEED: &str = "1";

/// Wall-clock limit for one program in the smoke run. Programs that loop
/// forever without asking for input (e.g. `poetry`) are stopped here.
const SMOKE_TIME_LIMIT: Duration = Duration::from_secs(5);

/// Keep at most this much stdout per run; the rest is read and discarded.
const STDOUT_CAP: usize = 1 << 20;

/// Programs that do not parse, with the reason.
const KNOWN_PARSE_FAILURES: &[(&str, &str)] = &[
    // Dense MS-BASIC style with no spaces around keywords (`FORI=1TO9`);
    // splitting keywords out of identifiers is intentionally not supported.
    ("superstartrek", "Expected number, got Identifier(\"TO9\")"),
];

/// Runtime errors the smoke run is expected to hit (program name, message).
/// Each is a bug in the original program, not in the interpreter.
const EXPECTED_RUNTIME_ERRORS: &[(&str, &str)] = &[
    // Velocity/coefficient answers make S1 > 20, overflowing `DIM T(20)`.
    ("bounce", "Subscript out of range: 21 (max 20)"),
    // Reads lines into `B$(24)` until the user types DONE; the script never does.
    ("life", "Subscript out of range: 25 (max 24)"),
    // Asking to move a disk that is not on the board leaves C=4 after
    // `FOR C=1 TO 3`, one past `DIM T(7,3)`.
    ("tower", "Subscript out of range: 4 (max 3)"),
];

/// Answers fed (in a cycle) to every program in the smoke run. They satisfy
/// numeric prompts, string prompts and two/three-value `INPUT`s; a
/// mismatched answer just triggers "Redo from start" and the next one is used.
const SMOKE_ANSWERS: &[&str] = &[
    "1", "YES", "2", "NO", "3", "1,1", "5", "Y", "10", "N", "0", "2,2", "4", "1,1,1",
];

/// Number of answer lines in the smoke script; after that the program hits
/// end of input and stops with "Input past end".
const SMOKE_SCRIPT_LINES: usize = 300;

/// Path to the CLI binary cargo built alongside the test binaries.
fn binary_path() -> PathBuf {
    let exe = format!("vibe-basic{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(exe)
}

/// Returns the corpus directory, fetching the pinned commit on first use.
fn corpus_dir() -> PathBuf {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());

    if let Ok(dir) = std::env::var("BCG_DIR") {
        return PathBuf::from(dir);
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("bcg-{}", &BCG_COMMIT[..12]));
    if dir.join("README.md").exists() {
        return dir;
    }

    // Fetch into a scratch directory, then rename, so an interrupted fetch
    // never leaves a half-populated corpus behind.
    let staging = dir.with_extension("partial");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).unwrap();
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .args(args)
            .current_dir(&staging)
            .stdout(Stdio::null())
            .status()
            .unwrap_or_else(|e| panic!("could not run git ({e}); set BCG_DIR to a checkout of {BCG_REPO}"));
        assert!(
            status.success(),
            "git {args:?} failed; set BCG_DIR to a checkout of {BCG_REPO} at {BCG_COMMIT}"
        );
    };
    git(&["init", "-q"]);
    git(&["fetch", "-q", "--depth", "1", BCG_REPO, BCG_COMMIT]);
    git(&["checkout", "-q", "FETCH_HEAD"]);
    std::fs::rename(&staging, &dir).unwrap();
    dir
}

/// All `.bas` programs in the corpus, as (name without extension, path), sorted by name.
fn corpus_programs() -> Vec<(String, PathBuf)> {
    let mut programs: Vec<(String, PathBuf)> = std::fs::read_dir(corpus_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "bas"))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), p))
        .collect();
    programs.sort();
    assert_eq!(
        programs.len(),
        BCG_PROGRAM_COUNT,
        "unexpected number of programs in the corpus"
    );
    programs
}

/// The result of one run of the CLI.
struct RunResult {
    /// Exit code, or `None` if the run was killed at the time limit.
    exit_code: Option<i32>,
    stdout: Vec<u8>,
    stderr: String,
}

/// Runs the CLI with `args`, feeding `stdin`, and kills it after `limit`.
fn run_cli(args: &[&OsStrLike], stdin: &[u8], limit: Duration) -> RunResult {
    let mut child = Command::new(binary_path())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to launch the vibe-basic binary");

    let mut child_stdin = child.stdin.take().unwrap();
    let input = stdin.to_vec();
    // The program may exit before reading everything; ignore broken pipes.
    let writer = thread::spawn(move || {
        let _ = child_stdin.write_all(&input);
    });
    let mut child_stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = [0u8; 64 * 1024];
        loop {
            match child_stdout.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let room = STDOUT_CAP.saturating_sub(kept.len());
                    kept.extend_from_slice(&buf[..n.min(room)]);
                }
            }
        }
        kept
    });
    let mut child_stderr = child.stderr.take().unwrap();
    let err_reader = thread::spawn(move || {
        let mut s = String::new();
        let _ = child_stderr.read_to_string(&mut s);
        s
    });

    let deadline = Instant::now() + limit;
    let exit_code = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status.code().unwrap_or(-1));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        thread::sleep(Duration::from_millis(10));
    };
    let _ = writer.join();
    RunResult {
        exit_code,
        stdout: reader.join().unwrap(),
        stderr: err_reader.join().unwrap(),
    }
}

type OsStrLike = std::ffi::OsStr;

/// Runs `f` over `items` on a pool of worker threads, returning results in input order.
fn parallel_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let workers = thread::available_parallelism().map_or(4, |n| n.get());
    let next = Mutex::new(0usize);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = {
                    let mut n = next.lock().unwrap();
                    let i = *n;
                    *n += 1;
                    i
                };
                if i >= items.len() {
                    break;
                }
                let r = f(&items[i]);
                results.lock().unwrap()[i] = Some(r);
            });
        }
    });
    results.into_inner().unwrap().into_iter().map(Option::unwrap).collect()
}

/// First line of a CLI error message, with the "Runtime error: " /
/// "Parse error: " prefix removed.
fn error_message(stderr: &str) -> Option<String> {
    stderr.lines().find_map(|line| {
        line.strip_prefix("Runtime error: ")
            .or_else(|| line.strip_prefix("Parse error: "))
            .map(str::to_string)
    })
}

/// Every program in the corpus parses, apart from the known failures.
#[test]
fn bcg_all_programs_parse() {
    let programs = corpus_programs();
    let results = parallel_map(&programs, |(name, path)| {
        let r = run_cli(
            &[OsStrLike::new("--debug"), path.as_os_str()],
            b"QUIT\n",
            Duration::from_secs(30),
        );
        let parse_error = r
            .stderr
            .lines()
            .find_map(|l| l.strip_prefix("Parse error: "))
            .map(str::to_string);
        (name.clone(), r.exit_code, parse_error)
    });

    let mut failures = BTreeMap::new();
    for (name, code, parse_error) in results {
        match parse_error {
            Some(msg) => {
                failures.insert(name, msg);
            }
            None => assert_eq!(code, Some(0), "{name}: --debug + QUIT did not exit cleanly"),
        }
    }
    let unexpected: Vec<_> = failures
        .iter()
        .filter(|(name, msg)| !KNOWN_PARSE_FAILURES.iter().any(|(n, m)| n == name && msg.contains(m)))
        .collect();
    let now_parsing: Vec<_> = KNOWN_PARSE_FAILURES
        .iter()
        .filter(|(n, _)| !failures.contains_key(*n))
        .collect();
    assert!(
        unexpected.is_empty() && now_parsing.is_empty(),
        "parse results changed.\nnew failures: {unexpected:#?}\n\
         listed in KNOWN_PARSE_FAILURES but now parse: {now_parsing:#?}"
    );
}

/// How a smoke run ended.
#[derive(Debug, PartialEq)]
enum Outcome {
    Finished,
    OutOfInput,
    TimedOut,
    Error(String),
}

/// Every program runs with a seed and scripted answers without hitting an
/// unexpected runtime error.
#[test]
fn bcg_seeded_smoke_run() {
    let script: String = SMOKE_ANSWERS
        .iter()
        .cycle()
        .take(SMOKE_SCRIPT_LINES)
        .map(|a| format!("{a}\n"))
        .collect();
    let programs: Vec<_> = corpus_programs()
        .into_iter()
        .filter(|(name, _)| !KNOWN_PARSE_FAILURES.iter().any(|(n, _)| n == name))
        .collect();

    let results = parallel_map(&programs, |(name, path)| {
        let r = run_cli(
            &[OsStrLike::new("--seed"), OsStrLike::new(SEED), path.as_os_str()],
            script.as_bytes(),
            SMOKE_TIME_LIMIT,
        );
        let outcome = match (r.exit_code, error_message(&r.stderr)) {
            (None, _) => Outcome::TimedOut,
            (Some(_), Some(msg)) if msg == "Input past end" => Outcome::OutOfInput,
            (Some(_), Some(msg)) => Outcome::Error(msg),
            (Some(0), None) => Outcome::Finished,
            (Some(code), None) => Outcome::Error(format!("exit code {code}: {}", r.stderr.trim())),
        };
        (name.clone(), outcome)
    });

    if std::env::var_os("BCG_REPORT").is_some() {
        for (name, outcome) in &results {
            eprintln!("{name:16} {outcome:?}");
        }
    }

    let errors: BTreeMap<&str, &str> = results
        .iter()
        .filter_map(|(name, o)| match o {
            Outcome::Error(msg) => Some((name.as_str(), msg.as_str())),
            _ => None,
        })
        .collect();
    let expected: BTreeMap<&str, &str> = EXPECTED_RUNTIME_ERRORS.iter().copied().collect();
    assert_eq!(
        errors, expected,
        "runtime errors differ from EXPECTED_RUNTIME_ERRORS (left: actual, right: expected)"
    );
}

/// (program name, scripted answers) for the golden-output tests.
const GOLDEN_RUNS: &[(&str, &str)] = &[
    // No input or RND: exercises PRINT TAB, CHR$(10) and number formatting.
    ("calendar", ""),
    ("3dplot", ""),
    // Seeded maze generation for a 10x8 maze.
    ("amazing", "10,8\n"),
    // Seed 1 picks 964: BAGELS, PICO PICO, PICO, FERMI PICO PICO, then the win.
    ("bagels", "NO\n123\n456\n789\n946\n964\nNO\n"),
    // A miss, a hit with a wrong word guess, a hit, then the right word.
    ("hangman", "Z\nE\nWRONG\nA\nPARASYMPATHOMIMETIC\nNO\n"),
    // Repeats buy 0, sell 0, feed 2000, plant 900. Once grain runs short the
    // game rejects a request and the answers fall out of step; with seed 1 the
    // player is impeached after year 5.
    ("hammurabi", "0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n0\n0\n2000\n900\n"),
];

/// Selected programs produce exactly the saved output for a seeded, scripted game.
#[test]
fn bcg_golden_outputs() {
    let dir = corpus_dir();
    let expected_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bcg_expected");
    let bless = std::env::var_os("BLESS").is_some();
    let mut mismatches = Vec::new();

    for (name, answers) in GOLDEN_RUNS {
        let path = dir.join(format!("{name}.bas"));
        let r = run_cli(
            &[OsStrLike::new("--seed"), OsStrLike::new(SEED), path.as_os_str()],
            answers.as_bytes(),
            Duration::from_secs(30),
        );
        assert_eq!(
            r.exit_code,
            Some(0),
            "{name}: did not finish cleanly\nstderr: {}",
            r.stderr
        );
        let actual = String::from_utf8_lossy(&r.stdout).into_owned();
        let expected_path = expected_dir.join(format!("{name}.txt"));
        if bless {
            std::fs::create_dir_all(&expected_dir).unwrap();
            std::fs::write(&expected_path, &actual).unwrap();
            continue;
        }
        let expected = std::fs::read_to_string(&expected_path).unwrap_or_else(|e| {
            panic!(
                "{name}: cannot read {}: {e} (run with BLESS=1)",
                expected_path.display()
            )
        });
        if actual != expected {
            let line = actual
                .lines()
                .zip(expected.lines())
                .position(|(a, e)| a != e)
                .map_or_else(
                    || "length differs".to_string(),
                    |i| format!("first difference at line {}", i + 1),
                );
            mismatches.push(format!(
                "{name}: output differs from {} ({line})",
                expected_path.display()
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
