# GW-BASIC Compatibility Plan

Goal: make vibe-basic run GW-BASIC programs and produce the same output GW-BASIC
would. The reference is the GW-BASIC User's Reference
(http://www.antonis.de/qbebooks/gwbasman/) and, where the manual is vague,
Microsoft's published GW-BASIC source (https://github.com/microsoft/GW-BASIC).

The general rule (see [Decisions](#decisions)): where vibe-basic and GW-BASIC
differ, vibe-basic's behaviour is the default, and the `--gw-strict` flag
switches to GW-BASIC's. A short list of decided exceptions changes the default
too.

## How to use this plan

- Work milestones roughly in order. Earlier milestones fix things that make
  existing programs produce wrong output; later ones add missing features.
- Check a task's box (`- [x]`) only when all of these are true:
  - the feature is implemented;
  - it has unit tests, and an integration or example test where behaviour is
    visible from the CLI;
  - `cargo test` passes;
  - `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass;
  - coverage is unchanged (every reachable new production line is covered; see
    "Test Coverage" in `README.md`).
- Update `README.md` and `vibe-basic-syntax.txt` in the same change as the
  feature.
- Two markers on tasks:
  - **Breaking:** changes vibe-basic's *default* behaviour; the note says what
    works today and what changes. Every one has been agreed (see
    [Decisions](#decisions)).
  - **Strict:** the GW-BASIC behaviour applies only with `--gw-strict`; the
    default stays as vibe-basic does it today. Test both modes.
- Every new keyword, statement or function name is also breaking for programs
  that use it as a variable or array name. This is accepted; fix any affected
  file in `examples/` (see [Findings](#findings)).
- Record design choices under [Decisions](#decisions) and anything surprising
  under [Findings](#findings) as you go, with the date.

---

## Milestones

### M0: Compatibility test harness and `--gw-strict`

- [ ] Add the `--gw-strict` command-line flag. The interpreter keeps a single
      setting that tasks read. Document it in `README.md` and the usage text,
      with a list of every behaviour it changes, kept up to date as **Strict:**
      tasks land.
- [ ] Add `tests/gwbasic_manual.rs`. It runs the manual's runnable examples
      with `--gw-strict` and compares each one against a checked-in expected
      output in `tests/gwbasic_expected/`, with `BLESS=1` to regenerate (same
      pattern as `tests/bcg_corpus.rs`).
- [ ] Check in the extracted example programs (`tests/gwbasic_manual/*.bas`),
      fixing the manual's typos (`INT(98. 89)`, `READ A, B, C,`) and skipping
      fragments that have `.` lines for elided code.
- [ ] Write the expected outputs by hand from the manual. Restore the column
      spacing the HTML collapsed (for example ` 2  6 ` instead of ` 2 6`), and
      check each one against the GW-BASIC source where they disagree.
- [ ] Keep a `KNOWN_FAILURES` list with a reason for each entry. Delete entries
      as milestones land; the test fails if a listed example starts passing, so
      the list cannot go stale.
- [ ] Make the bcg corpus tests fail on any parse warning, such as an unknown
      character being skipped.

### M1: Lexer and parser correctness

- [ ] `'` comment after a statement: `10 X = 5 ' note`, `PRINT 5 ' note`,
      `GOTO 20 ' note`, `FOR I=1 TO 2 ' note`.
- [ ] An unclosed string literal ends at the end of its line. Today it runs into
      the following lines. **Breaking:** a program that relies on a string
      continuing onto the next line changes.
- [ ] `RND` with no argument is a function call, not a variable.
      **Breaking:** a variable named `RND` stops working.
- [ ] `&H` hex and `&O` / `&` octal integer literals.
- [ ] `MOD` operator, with GW-BASIC precedence (between `\` and `+ -`).
- [ ] `\` integer division operator, with precedence between `* /` and `MOD`.
- [ ] `EQV` and `IMP` logical operators. **Breaking (with `MOD`):** variables
      named `MOD`, `EQV` or `IMP` stop working.
- [ ] Unknown characters are a `Syntax error`, not a warning that skips them.
      **Breaking:** programs with stray characters that run today will fail.
- [ ] Reserve every GW-BASIC built-in function name, following GW-BASIC's rule
      (see [Decisions](#decisions)). An implemented function is called. An
      unimplemented one, such as `FRE(0)` before M6 adds it, raises a clear
      error (for example `Feature not available: FRE`) instead of acting as an
      auto-dimensioned array. Functions that belong to features that will never
      be implemented (`PEEK`, `INP`, `USR`, `VARPTR`, `VARPTR$`, `PEN`,
      `IOCTL$`) are reserved too, but give `Syntax error`. Any other name
      followed by `(` stays an array, auto-dimensioned to 10, as today.
      **Breaking:** programs that use a GW-BASIC function name as a variable or
      array name. None of the bcg programs or `examples/` do.
- [ ] Calling a user function `FNx` that was never defined raises
      `Undefined user function` (GW-BASIC error 18). Today `PRINT FNX(1)`
      prints ` 0`. **Breaking:** programs that call undefined `FN` functions
      will fail.
- [ ] Rename variables in `examples/` that collide with GW-BASIC reserved words:
      `BASE` in `gosub.bas`, and `AS` and `NAME$` in `pirate.bas`. Do this
      before the milestone that reserves each word.
- [ ] Line numbers. Default: any line number vibe-basic accepts today (`u32`).
      **Strict:** 0–65529, with `Syntax error` outside that range.

### M2: Types, numbers and random numbers

GW-BASIC has integer, single and double types. vibe-basic uses one f64 type for
every number today.

- [ ] Integer (`%`) variables hold whole numbers. Assigning a fractional value
      rounds it (`A% = 7.6` → `8`). Default range: 64-bit signed, matching the
      64-bit bitwise operators today. **Strict:** 16-bit signed, `Overflow`
      outside -32768..32767. **Breaking:** `A% = 7.6 : PRINT A%` prints ` 7.6`
      today.
- [ ] Single (`!`) variables: f32 storage and arithmetic, in both modes.
- [ ] Double (`#`) variables: f64, in both modes.
- [ ] Default type of variables without a suffix, and of literals without a
      suffix. Default: double, as today, so existing programs keep their
      precision. **Strict:** single, as in GW-BASIC, with GW-BASIC's literal
      rules (a literal is double only with a `#` suffix, a `D` exponent, or
      more than 7 digits), so `1/3` is computed in f32. `DEFINT`, `DEFSNG`,
      `DEFDBL` and `DEFSTR` override the default in both modes.
- [ ] Type-suffixed literals: `5%`, `1.5!`, `1.5#`.
- [ ] `DEFINT`, `DEFSNG`, `DEFDBL`, `DEFSTR` letter ranges.
- [ ] `Type mismatch` whenever a value of the wrong type is assigned: a string
      to a numeric variable, or a number to a string variable. This covers
      `LET`, `INPUT`, `READ`, `SWAP` and function arguments. Numeric-to-numeric
      assignment converts (rounding into integers) rather than failing.
      **Breaking:** `A=5: A="X": PRINT A` prints `X` today.
- [ ] Number to text in `PRINT` and `STR$`. Default: as today, but each type is
      printed with its own shortest exact representation, so an f32 single
      prints `0.1`, not the f64 expansion `0.10000000149011612`.
      **Strict:** a leading space or `-`, a trailing space for `PRINT`, no
      leading `0` before `.`, 7 significant digits for single and 16 for double
      (`1/3` prints `.3333333`).
- [ ] Exponent form. Default: as today (`PRINT 1E20` prints
      `100000000000000000000`). **Strict:** GW-BASIC's form, `1E+20` for
      singles and `1D+20` for doubles, with GW-BASIC's switch points between
      plain and exponent form. Test large and small numbers in both modes.
- [ ] Round non-integer arguments wherever a whole number is expected, in both
      modes, using the same rounding as `CINT` (check how halves round against
      the GW-BASIC source). Audit every such place: string-function lengths,
      positions and character codes (`SPACE$`, `STRING$`, `LEFT$`, `RIGHT$`,
      `MID$`, `INSTR`, `CHR$`), array subscripts and `DIM` sizes, `ON n GOTO`/
      `GOSUB`, `LOCATE`, `COLOR`, `CLS`, and the new statements as they are
      added. `TAB` and `SPC` already round. **Breaking:** `SPACE$(2.6)` gives
      2 spaces today and will give 3; `STRING$(2.6,65.6)` gives `AA` and will
      give `BBB`; `MID$("ABC",1.5,1)` gives `A` and will give `B`.
- [ ] `CINT`, `CSNG` and `CDBL` follow the type rules. **Strict:** `CINT` gives
      `Overflow` outside -32768..32767.
- [ ] Integer operands for `AND`, `OR`, `XOR`, `NOT`, `EQV`, `IMP`, `\` and
      `MOD`. Default: 64-bit, as today (`100000 AND 3` is 0, `NOT 40000` is
      -40001). **Strict:** `Overflow` outside -32768..32767.
- [ ] `Division by zero` and `Overflow`. Default: stop with a runtime error, as
      today. **Strict:** print the message, use machine infinity, and continue,
      as GW-BASIC does.
- [ ] Copy GW-BASIC's random number generator from the published source, so the
      same seed gives the same numbers as GW-BASIC. Replace `StdRng`.
      **Breaking:** every `--seed` run produces different numbers; regenerate
      the bcg golden outputs (`BLESS=1`) and review the seeded tests.
- [ ] `--seed <n>` sets the GW-BASIC generator's seed, as `RANDOMIZE n` would.
- [ ] Default seed. Without `--seed`, vibe-basic seeds from system entropy, so
      `RND` differs on every run. **Strict:** GW-BASIC's fixed start-up seed,
      so a program without `RANDOMIZE` gives the same sequence on every run.
      `--seed` overrides both.
- [ ] `RANDOMIZE` statement, giving the same numbers as GW-BASIC. Today every
      form is a parse error (`Expected '=' after variable in LET`).
      - `RANDOMIZE n` reseeds from `n`, which may be any numeric expression;
        fractions are not rounded.
      - `RANDOMIZE` with no argument prints
        `Random number seed (-32768 to 32767)?`, reads a line, and reseeds
        from it.
      - `RANDOMIZE TIMER` works once `TIMER` exists (M5); it needs no special
        case.
      - With `--seed`, `--seed` wins: every `RANDOMIZE` leaves the generator
        alone, so the whole run depends only on `--seed` and stays
        reproducible even with `RANDOMIZE TIMER`. A bare `RANDOMIZE` still
        prints its prompt and reads a line, so input is read the same way with
        or without `--seed`; the answer is ignored.
- [ ] `RND(0)` repeats the last number and `RND(-n)` reseeds from `n`, giving
      the same numbers as GW-BASIC. **Breaking:** today `RND(1)=RND(0)` and
      `RND(-1)=RND(-1)` are both false.

### M3: Control flow

- [ ] `WHILE` … `WEND`, nested, with `WHILE without WEND` and
      `WEND without WHILE`.
- [ ] Confirm `ON n GOTO` has tests. It works but the README doesn't list it.
- [ ] `IF … THEN line ELSE line`, and `IF … GOTO line`.
- [ ] `ON ERROR GOTO line`, and `ON ERROR GOTO 0`.
- [ ] `RESUME`, `RESUME NEXT`, `RESUME line`.
- [ ] `ERROR n`, plus the `ERR` and `ERL` functions.
- [ ] `SWAP a, b`.
- [ ] `STOP` already halts with `Break in line N`: on stderr without the
      debugger, and as a debugger stop with `--debug`. Switch to GW-BASIC's
      `Break in nnn` text plus vibe-basic's context, as decided for M4. `STOP`
      must keep entering the debugger.
- [ ] Ctrl-C breaks the program, like `STOP`. See [Decisions](#decisions).
      - A Ctrl-C handler (for example the `ctrlc` crate) only sets an atomic
        "break requested" flag. The keyboard-mode `INKEY$` reader (M5) sets
        the same flag when it sees Ctrl-C as a key.
      - The interpreter checks the flag before starting each statement, so the
        statement that was running when Ctrl-C was pressed finishes, and a
        `GOTO` or `GOSUB` it made has already taken effect. The same check
        point serves event trapping (M11).
      - With `--debug` (local or remote), the program stops exactly as `STOP`
        does, using the existing resume point (`start_stmt_idx`), so `RUN` or
        `CONT` continues with the next statement. The debugger prints the break
        message.
      - Without the debugger, print the break message on stderr, restore the
        terminal, and exit with status 130 (the usual code for Ctrl-C).
      - At the debugger prompt, when no program is running, Ctrl-C does not
        quit vibe-basic.
      - A blocked `INPUT` can't be interrupted with Rust's standard input, so
        Ctrl-C takes effect when the line is entered. A second Ctrl-C while a
        break is already pending quits immediately, in both modes, as an
        escape hatch.
      - Tests: set the flag directly in unit tests (with and without the
        debugger, mid-line and at a jump). Add a Unix-only integration test
        that sends SIGINT to the child process.
- [ ] `FOR` with a non-integer `STEP` and with `STEP 0`, and modifying the loop
      variable inside the loop, all match GW-BASIC. **Breaking:** possibly;
      record any difference found under [Findings](#findings).
- [ ] `NEXT` without a variable, and `NEXT I, J`.

### M4: Error messages

GW-BASIC's message text, plus vibe-basic's file line and source context, by
default (see [Decisions](#decisions)).

- [ ] Switch every runtime and parse error to GW-BASIC's message text, keeping
      vibe-basic's context. For example `Runtime error: Line 999 not found`
      becomes `Undefined line number in 20`, still followed by
      `at line 2: 20 GOTO 999`. **Breaking:** message text changes; update the
      tests and golden files that check it.
- [ ] Map every error to its GW-BASIC error number, so that `ERR` (from M3)
      returns the right value.
- [ ] Missing jump targets. vibe-basic already reports them only when the jump
      runs, as GW-BASIC does (see [Findings](#findings)), so keep that timing.
      Add tests: a jump that is taken (`GOTO 999`) is a run-time error, and a
      jump that is never taken (`IF 0 THEN GOTO 999`) runs without error.
- [ ] `DIM` errors use GW-BASIC's text: redimensioning gives
      `Duplicate Definition` instead of `Array A already dimensioned`.

### M5: Strings and console I/O

- [ ] `LINE INPUT ["prompt";] a$`.
- [ ] `INPUT` matches GW-BASIC: `?Redo from start`, quoted strings containing
      commas, and `INPUT;`, which stays on the same line. **Breaking:** the
      message is `Redo from start` today.
- [ ] `MID$(a$, n[, m]) = b$` statement.
- [ ] `PRINT USING` with the full set of format characters: `#`, `.`, `+`, `-`,
      `**`, `$$`, `**$`, `,`, `^^^^`, `!`, `&`, `\  \` and `_`.
- [ ] `WRITE` statement (comma-separated output with quoted strings).
- [ ] `?` as shorthand for `PRINT`.
- [ ] `INKEY$` mode detection. At startup, check whether the program's input is
      a terminal (`std::io::IsTerminal` on stdin). A terminal uses keyboard
      mode; anything else (a pipe, a file, the remote debugger's socket) uses
      stream mode. See [Decisions](#decisions).
- [ ] `INKEY$` in stream mode (no keyboard). Return the next character from
      the same buffered input that `INPUT` reads, so scripts can mix keystrokes
      and whole lines. A newline comes back as `CHR$(13)`, like Enter. When the
      input is exhausted, raise `Input past end` instead of returning `""`, so
      a wait loop such as `IF INKEY$="" THEN 8139` fails instead of hanging.
      Today `INKEY$` is read as a string variable that is always `""`, so that
      loop in `examples/pirate.bas` spins forever.
- [ ] `INKEY$` in keyboard mode. Read single keys without waiting and without
      echo, using a new dependency such as `crossterm`. Return `""` when no key
      is waiting. Enter is `CHR$(13)`, and arrow and function keys are
      `CHR$(0)` plus the GW-BASIC scan code.
      - Turn on key-at-a-time (raw) mode at the first `INKEY$` (or the first
        `KEY(n) ON`, M11), and switch back to normal line mode for `INPUT`,
        `LINE INPUT`, the debugger prompt, and on exit.
      - Restore the terminal on every exit path: normal end, runtime error,
        panic, and Ctrl-C.
      - In raw mode Ctrl-C arrives as a key, not a signal, so the reader sets
        the M3 "break requested" flag instead of returning it.
      - In raw mode the terminal no longer adds a carriage return to a newline,
        so `PRINT` must write `\r\n` while raw mode is on.
      - Tests: unit tests for the scan-code mapping, and for the mode switching
        through a mockable key source. A real terminal can't be tested in CI,
        so add a manual check script under `examples/`.
- [ ] `INPUT$(n)`.
- [ ] `POS(0)` and `CSRLIN`, read from the screen buffer's cursor (M8).
      `POS(0)` can ship first using the column that `PRINT` already tracks.
- [ ] `WIDTH n`, which sets the wrap width at run time, and its interaction with
      `--wrap-width`. **Breaking:** a program could override the wrap width
      the user chose on the command line.
- [ ] `LPRINT` and `LPRINT USING`, with the same syntax as `PRINT` and
      `PRINT USING`. See [Decisions](#decisions).
      - Output goes to stdout by default. A new `--printer <path>` flag sends it
        to a file instead, truncated at the start of each run.
      - The printer has its own print column, separate from the screen's.
        `TAB`, `SPC` and comma zones in `LPRINT` count from it.
      - The printer wraps at 80 columns, as in GW-BASIC, independent of
        `--wrap-width`.
      - Control characters such as `CHR$(12)` (form feed) and printer escape
        codes are written through unchanged.
      - Behaviour is the same with `--gw-strict`.
- [ ] `LPOS(x)` returns the printer's column.
- [ ] `WIDTH "LPT1:", n` sets the printer width (1–255); `255` turns wrapping
      off.
- [ ] `DATE$`, `TIME$` and `TIMER`.
- [ ] `STR$`, `VAL`, `HEX$` and `OCT$` follow the M2 number rules (including
      the **Strict:** formatting).
- [ ] Range checks for string-function arguments (see
      [Decisions](#decisions)), in `SPACE$`, `STRING$`, `INSTR`, `LEFT$`,
      `RIGHT$` and `MID$`.
      - Always: a negative length or count, a start position below 1, or a
        character code outside 0–255 raises `Illegal function call`.
        **Breaking:** `SPACE$(-1)`, `LEFT$("ABC",-1)`, `RIGHT$("ABC",-1)` and
        `MID$("ABC",2,-1)` return `""` today, and `STRING$(2,256)` returns
        `ÿÿ`.
      - Default: no upper limit on lengths and positions, as today.
        **Strict:** GW-BASIC's 255 limit, so `SPACE$(256)`,
        `STRING$(256,65)`, `INSTR(256,…)`, `LEFT$(a$,256)` and
        `MID$(a$,256)` raise `Illegal function call`.
      - `INSTR` with an empty search string: settle `INSTR(5,"AB","")` and
        `INSTR("","")` against the GW-BASIC source. Today the first returns 3,
        which matches neither possible GW-BASIC answer (5 or 0).
- [ ] String length. Default: no limit, as today. **Strict:** strings longer
      than 255 characters give `String too long`.

### M6: Program and variable statements

- [ ] `OPTION BASE 0|1`.
- [ ] `CLEAR`. Its memory arguments are accepted and ignored.
- [ ] `TRON` and `TROFF`: print `[line]` before each line runs.
- [ ] `DEF FN` with string functions and typed parameters. Redefining a
      function: default replaces it, as today. **Strict:**
      `Duplicate Definition`.
- [ ] `ERASE` errors match GW-BASIC.
- [ ] `RESTORE` to a line that has no `DATA`, and `Out of DATA`.
- [ ] `SYSTEM`, which exits the interpreter.
- [ ] `ENVIRON$` and `ENVIRON`.
- [ ] `FRE(x)`, returning a plausible constant.
- [ ] `CHAIN` and `COMMON`.

### M7: File I/O

- [ ] `OPEN` in both syntaxes (`OPEN "O",#1,"f"` and
      `OPEN "f" FOR OUTPUT AS #1`), with `CLOSE`.
- [ ] Sequential files: `PRINT #`, `PRINT # USING`, `WRITE #`, `INPUT #` and
      `LINE INPUT #`.
- [ ] `OPEN "LPT1:" FOR OUTPUT AS #n` writes to the printer destination
      (stdout or `--printer`), and `WIDTH #n, size` changes the printer width
      while it is open.
- [ ] `EOF`, `LOF`, `LOC` and `FREEFILE`.
- [ ] Random-access files: `FIELD`, `LSET`, `RSET`, `GET #` and `PUT #`, using
      the existing `MKI$`/`CVI` family.
- [ ] `INPUT$(n, #f)`.
- [ ] File management: `KILL`, `NAME`, `FILES`, `MKDIR`, `CHDIR` and `RMDIR`.
- [ ] File errors: `File not found`, `Bad file number`, `Input past end` and
      `File already open`.
- [ ] Tests use temporary directories so they run in parallel and never touch
      the repo.

### M8: Text screen

Text-mode screen control beyond `CLS`, `LOCATE` and `COLOR`, built on an
in-memory screen buffer. The buffer has to be fast enough for animation (see
[Decisions](#decisions)).

- [ ] Screen buffer model: a grid of cells (character, foreground, background,
      blink), the cursor position and the current colour. `PRINT`, `CLS`,
      `LOCATE`, `COLOR` and scrolling all update it. Rows are stored as a ring,
      so scrolling is O(1). Size (see [Decisions](#decisions)):
      - stdout is a terminal: the terminal's rows and columns, read at
        startup;
      - stdout is not a terminal: 80 × 25, today's `LOCATE` limits, so tests
        are deterministic;
      - **Strict:** 80 × 25 always, and the screen wraps at 80 unless
        `--wrap-width` is given.
- [ ] Stream mode stays as today. When stdout is not a terminal (pipes, files,
      tests), output is written exactly as now, so existing tests and golden
      files don't change. The buffer is still updated, so `SCREEN()`,
      `CSRLIN` and `POS` work.
- [ ] Full-screen mode. When stdout is a terminal, the first `CLS` or `LOCATE`
      (the existing `screen_mode_active` switch) clears the terminal and
      hands drawing to the renderer. Before that, output is plain text as
      today. On exit (normal end, error, Ctrl-C, panic), restore colours and
      cursor visibility and leave the cursor below the last line used.
- [ ] Diff renderer. Keep a copy of what the terminal shows. At each flush,
      write only the cells that changed, joining runs into one write, using the
      fewest cursor moves and colour changes, and sending the whole frame in a
      single write through a buffered writer.
- [ ] Flush points: before waiting for input (`INPUT`, `LINE INPUT`, and an
      `INKEY$` that finds no key, which is the natural end of a frame in an
      animation loop), on `STOP`, break, error and program end, and at most
      every ~16 ms during long runs without input, checked cheaply (for
      example every N statements), so progress stays visible.
- [ ] Scrolling past the last row uses the terminal's own scroll instead of
      redrawing every cell.
- [ ] `SCREEN(row, col[, z])` returns the character code at a position, or the
      colour attribute when `z` is non-zero, read from the buffer.
- [ ] Performance tests. Unit tests count the bytes the renderer writes, so a
      frame that moves one character writes a small, fixed amount whatever the
      screen size. Add `examples/animation.bas` (for example a bouncing ball
      using `LOCATE`, `PRINT` and `INKEY$`) and an ignored-by-default benchmark
      that reports frames per second.
- [ ] Terminal resize while running: keep the buffer size fixed, and redraw it
      in full when the terminal size changes.
- [ ] `LOCATE` argument checks against the buffer size instead of the fixed
      25 × 80 used today. `Illegal function call` outside it, as now.
- [ ] `COLOR` in text mode: the 16 foreground and 8 background colours, with
      blinking at foreground values of 16 and above.
- [ ] `VIEW PRINT top TO bottom` (text scrolling region).
- [ ] `KEY ON` and `KEY OFF` (the function-key label line), accepted and
      ignored.

### M9: Graphics

All of GW-BASIC's graphics, shown in a separate window (see
[Decisions](#decisions)). The framebuffer is independent of the window, so
most of this milestone is testable without a display.

- [ ] Window backend. Choose the crate; `minifb` is the likely fit, because its
      `update()` call processes window events on the calling thread, so the
      interpreter can stay on the main thread (macOS requires window events on
      the main thread). `winit` with `pixels` or `softbuffer` is the
      alternative if `minifb` falls short.
- [ ] Display detection: on Linux, a display exists only if `DISPLAY` or
      `WAYLAND_DISPLAY` is set; on any platform, an SSH session with no
      forwarded display has none; a build without the window feature has none.
- [ ] No display: the program fails to run. After parsing and before running
      anything, if the program contains a graphics statement or function and
      there is no display, exit with an error naming the first graphics line,
      for example `Graphics need a display: SCREEN at line 10` (exit status 1).
      If opening the window still fails at run time, stop with a runtime error
      at that line.
- [ ] Window lifecycle. The window opens at the first `SCREEN` that selects a
      graphics mode, and closes on `SCREEN 0`, which returns text output to
      the terminal. When the program ends in a graphics mode, keep the window
      open until a key is pressed or the window is closed, so the final
      picture stays visible (GW-BASIC also leaves it on screen). Closing the
      window while the program runs counts as Ctrl-C (M3).
- [ ] Scaling: scale the window up to a comfortable size with whole-number
      factors, and correct the non-square pixels of the 200-line modes so
      circles look round.
- [ ] Keyboard input from the window. While a graphics mode is active, the
      window is the screen and the keyboard: `INKEY$`, `INPUT`, `LINE INPUT`,
      `INPUT$` and `ON KEY` (M11) read the window's key events, and `INPUT`
      echoes and edits its line in the framebuffer. Map window keys to the
      same codes as the M5 keyboard mode (Enter is `CHR$(13)`, special keys
      are `CHR$(0)` plus the scan code), and Ctrl-C to break.
- [ ] Event pumping. Process window events at every flush point and at least
      every ~16 ms while the program runs, so the window stays responsive
      during long loops without input.
- [ ] Builds. Put the window backend behind a Cargo feature, on by default.
      Turn it off where its platform libraries aren't available (likely the
      `x86_64-unknown-linux-musl` build and the Linux-to-Windows cross-builds;
      confirm in CI). Without the feature, graphics programs fail to run, as
      with no display.
- [ ] Debugger. The window keeps showing the program's screen while the
      program is stopped at a breakpoint, `STOP` or Ctrl-C, and the debugger
      prompt stays in the terminal.
- [ ] Pixel framebuffer with GW-BASIC's screen modes: `SCREEN` statement for
      modes 0 (text), 1 (320 × 200, 4 colours), 2 (640 × 200, 2 colours), and
      the EGA/VGA modes GW-BASIC supports (7, 8, 9, 10). Mode switches clear
      the screen as GW-BASIC does.
- [ ] Text in graphics modes: `PRINT`, `LOCATE` and `COLOR` draw characters
      into the framebuffer with an 8 × 8 (or 8 × 14) font.
- [ ] `PSET` and `PRESET`, with `STEP` relative coordinates and the last
      point reference.
- [ ] `LINE`, including `B` (box), `BF` (filled box) and the line-style mask.
- [ ] `CIRCLE`, including arcs (start and end angles), aspect ratio and
      negative angles that draw radii.
- [ ] `DRAW` and its macro language (`U D L R E F G H M B N A TA C S P X`).
- [ ] `PAINT`, including tile patterns and the background argument.
- [ ] `PALETTE` and `PALETTE USING`, and `COLOR` in graphics modes.
- [ ] `VIEW` (graphics viewport) and `WINDOW` (world coordinates, `SCREEN`
      option), plus `PMAP`.
- [ ] `POINT(x, y)` and `POINT(n)`.
- [ ] Graphics `GET` and `PUT` with GW-BASIC's array layout and the `PSET`,
      `PRESET`, `AND`, `OR` and `XOR` actions.
- [ ] `PCOPY` between display pages, and the page arguments of `SCREEN`.
- [ ] Rendering performance: same frame and flush model as the text screen
      (M8), presenting a frame to the window at each flush, so graphics
      animation stays smooth. Benchmark with an animated example in
      `examples/`.
- [ ] Tests: unit tests on the framebuffer (pixel contents after each
      statement), checked against the manual's examples, run through the
      interpreter's API with no window, so they work in CI. A CLI test checks
      that a graphics program fails with the no-display error when no display
      is available.

### M10: Sound

All of GW-BASIC's sound, detected and supported where the environment allows
(see [Decisions](#decisions) and the open sound-backend question).

- [ ] Audio backend using `rodio` with default features off (no audio-file
      decoders). A custom source generates the PC speaker's square wave at the
      requested frequency. Each note is one queued source in a `rodio` sink,
      so the sink's queue gives `MB` background music, `PLAY(n)` and
      `ON PLAY(n)` directly; stopping the sink gives `SOUND f, 0`; and waiting
      on the sink gives foreground music.
- [ ] Builds. Put the audio backend behind a Cargo feature, on by default.
      Install the ALSA development package (`libasound2-dev`) in the Linux CI
      jobs. Turn the feature off where it can't build (likely the
      `x86_64-unknown-linux-musl` build; confirm the Linux-to-Windows
      cross-builds in CI). Without the feature, behave as if there were no
      audio device.
- [ ] Silence ALSA's own warnings (for example `ALSA lib ... cannot find card`)
      while looking for a device on Linux, so they don't mix with program
      output.
- [ ] No audio device. Sound statements are silent. Default: they don't wait
      for the note's duration, so the program runs on at full speed.
      **Strict:** they wait for each note's duration (in the same foreground
      and background way as real sound), because GW-BASIC programs use `SOUND`
      and `PLAY` for timing. `PLAY(n)` reports the background queue
      consistently in both cases.
- [ ] Audio device detection at the first sound statement: no default output
      device, or a failure to open it, means no audio device.
- [ ] `BEEP`: an 800 Hz tone for ¼ second when audio is available, otherwise
      BEL (`\a`) to stdout.
- [ ] `SOUND freq, duration` (duration in clock ticks, 18.2 per second),
      including `SOUND freq, 0` to stop the current sound.
- [ ] `PLAY` and its music macro language: notes, `O`, `<`, `>`, `L`, `T`, `P`,
      `N`, `MN`/`ML`/`MS`, dotted notes, sharps and flats, and `X` for
      substrings.
- [ ] Foreground (`MF`) and background (`MB`) music, with GW-BASIC's
      32-note background queue.
- [ ] `PLAY(n)` returns the number of notes left in the background queue.
- [ ] `ON PLAY(n) GOSUB line` and `PLAY ON`/`OFF`/`STOP`, using the event
      trapping in M11.
- [ ] Tests: a recording backend that captures (frequency, duration) events, so
      `PLAY` and `SOUND` are tested without an audio device.

### M11: Devices and events

Only `STRIG`, `STICK`, `ON KEY`, `ON TIMER` and `ON STRIG` (see
[Decisions](#decisions)).

- [ ] Event trapping core. Traps are checked before each statement (the same
      point as the M3 Ctrl-C check). A trap that fires runs its `GOSUB`;
      `RETURN` resumes the interrupted program. While the handler runs, that
      trap is held (`STOP` state) and re-enabled on `RETURN`, as in GW-BASIC.
      `ON … STOP` holds events and fires them when turned back `ON`.
- [ ] `ON KEY(n) GOSUB line`, `KEY(n) ON`/`OFF`/`STOP`, and `KEY n, x$` for the
      user-defined trap keys (15–20), using the keyboard mode from M5. In
      stream mode (no keyboard), `KEY(n) ON` is accepted but traps never
      fire; input characters go to `INKEY$`/`INPUT` as usual. Test both
      modes.
- [ ] `ON TIMER(n) GOSUB line` and `TIMER ON`/`OFF`/`STOP`, using real
      elapsed time.
- [ ] Joystick backend (for example the `gilrs` crate) and detection.
- [ ] `STICK(n)` returns joystick coordinates. With no joystick, return the
      centre position.
- [ ] `STRIG(n)` function, `STRIG ON`/`OFF`, `ON STRIG(n) GOSUB line` and
      `STRIG(n) ON`/`OFF`/`STOP`. With no joystick, buttons are never pressed.
- [ ] Tests: drive traps with a fake key source, a fake clock and a fake
      joystick.

### M12: Command-line RENUM

`RENUM` is a command-line option, not an editor command (see
[Decisions](#decisions)).

- [ ] Add the renumber option: `--renum` alone uses GW-BASIC's defaults
      (start 10, from the first line, step 10), and `--renum=new,old,inc`
      sets them in GW-BASIC's order, with empty fields taking the default
      (`--renum=100,,5`). A value is only accepted after `=`, so
      `--renum prog.bas` is never ambiguous. It renumbers the program, saves
      it back to the source file, and then runs it. Reject malformed values
      (`--renum=abc`, more than three fields) with a usage error.
- [ ] Update every line-number reference: `GOTO`, `GOSUB`, `THEN`, `ELSE`,
      `ON … GOTO`/`GOSUB` lists, `RESTORE`, `RESUME`, `RETURN n`,
      `ON ERROR GOTO`, `ON KEY`/`TIMER`/`STRIG`/`PLAY … GOSUB`, and `ERL`
      comparisons (check the GW-BASIC source for exactly which `ERL` forms it
      renumbers).
- [ ] Rewrite the source text in place, changing only line numbers and
      references, so spacing, case and comments are kept. References inside
      strings, `REM`, `'` comments and `DATA` are left alone.
- [ ] A reference to a line that doesn't exist is left unchanged with a
      warning (`Undefined line nnn in mmm`, as GW-BASIC prints). New numbers
      that would reorder lines or exceed the line-number limit are an error,
      and nothing is written.
- [ ] Safety: parse the program first and write nothing if it doesn't parse;
      write to a temporary file and rename it over the original, so a failure
      can't leave a half-written file.
- [ ] Backup: before replacing the file, copy the original to
      `<file>.bak` (for example `prog.bas.bak`), overwriting any earlier
      backup. Add `*.bak` to `.gitignore`.
- [ ] If the backup or the rewrite fails (for example a read-only file),
      report the error and don't run the program.
- [ ] If renumbering changes nothing, don't rewrite the file or the backup.
- [ ] Warnings and a one-line `Renumbered N lines` summary go to stderr, so
      the program's stdout stays clean. With `--gw-strict`, new numbers above
      65529 are an error.
- [ ] Tests: renumber the bcg corpus programs into a temporary directory and
      check they still parse and produce the same golden output.

### Not implemented

No implementation and no code to detect them and report them as unsupported
(see [Decisions](#decisions)). Statements fail to parse; the function forms are
on the M1 reserved list and give `Syntax error`.

- Hardware: `PEEK`, `POKE`, `INP`, `OUT`, `WAIT`, `DEF SEG`, `DEF USR`, `USR`,
  `CALL`, `VARPTR`, `VARPTR$`, `BLOAD`, `BSAVE`.
- Devices and events outside the M11 subset: `PEN`, `ON PEN`, `COM`, `ON COM`,
  `IOCTL`, `IOCTL$`.
- Editor and direct-mode commands: `AUTO`, `LIST`, `LLIST`, `DELETE`, `EDIT`,
  `LOAD`, `SAVE`, `MERGE`, `NEW`, `RUN`, and `RENUM` as a statement. (The
  debugger's own `LIST` and `RUN` commands are unaffected, and `RENUM` is
  available on the command line, M12.)
- `SHELL`.

---

## Decisions

Format: date, the decision, and why. Open questions are listed until they are
decided.

### Decided

- **2026-11-30 — General rule: vibe-basic by default, GW-BASIC with
  `--gw-strict`.** Where the two differ, vibe-basic's behaviour (including its
  limits for integers, strings and other types) is the default, and
  `--gw-strict` switches to GW-BASIC's behaviour and limits. Behind
  `--gw-strict` so far: line numbers above 65529, strings longer than 255
  characters, integer overflow, redefining a function, division by zero,
  number formatting (including exponent form), singles as the default type
  for unsuffixed variables and literals, the 255 limit on
  string-function arguments, the fixed start-up random seed, the 80 × 25
  screen, and waiting out note durations when there is no audio device. This
  replaces the open "breaking changes" question.
- **2026-11-30 — Exceptions that change the default.** These follow GW-BASIC
  in both modes: reserved words (including the function names), type checking
  on assignment, rounding when assigning to an integer, error message text,
  the random number generator, f32 singles, the lower-bound range checks on
  string-function arguments, and rounding of whole-number arguments.
- **2026-11-30 — Number model.** Singles are always f32 and doubles always
  f64, because they are separate types. Variables and literals without a type
  suffix are doubles by default, as in vibe-basic today, and singles with
  `--gw-strict`, as in GW-BASIC. Integers (`%`) are 64-bit by default and
  16-bit with `--gw-strict`.
- **2026-11-30 — Whole-number arguments are rounded, always.** Where a
  statement or function expects a whole number, a fractional argument is
  rounded to the nearest one, as GW-BASIC does (`SPACE$(2.6)` is 3 spaces),
  in both modes. vibe-basic truncates today.
- **2026-11-30 — Exponent form follows the general rule.** vibe-basic's
  output by default; GW-BASIC's `1E+20` / `1D+20` form with `--gw-strict`,
  together with the rest of the number formatting.
- **2026-11-30 — Type checking on assignment.** Assigning a value of the wrong
  type fails with `Type mismatch`, in both modes. Assigning a fractional number
  to an integer variable rounds it (`A% = 7.6` gives `8`), which is a
  conversion between numeric types, not a type error.
- **2026-11-30 — Reserved words.** New GW-BASIC keywords are reserved even
  though this breaks programs that use them as names. Affected files in
  `examples/` are changed so they run.
- **2026-11-30 — No crunched code.** vibe-basic won't read code written
  without spaces around keywords (`FORI=1TO9`); it is bad practice, and
  supporting it would change how every identifier is lexed. vibe-basic's
  parsing stays as it is, and `superstartrek` stays a known parse failure in
  the bcg tests.
- **2026-11-30 — String-function range checks.** Arguments below the valid
  range (negative lengths and counts, start positions below 1) and character
  codes outside 0–255 are errors in both modes. vibe-basic's own upper limits
  stay the default (no 255 limit on string length or positions); GW-BASIC's
  255 limits apply with `--gw-strict`.
- **2026-11-30 — Copy GW-BASIC's random number generator.** The same seed gives
  the same numbers as GW-BASIC, for `RANDOMIZE n`, `RND(-n)` and `--seed`.
  Existing seeded runs and bcg golden outputs change once. This replaces the
  earlier "keep `StdRng`" decision.
- **2026-11-30 — Error messages: GW-BASIC's text plus vibe-basic's context.**
  For example `Undefined line number in 20` followed by
  `at line 2: 20 GOTO 999`. This is the default, not a `--gw-strict` option.
- **2026-11-30 — Graphics and sound: all of it, where possible.** Every
  graphics and sound statement is implemented. vibe-basic detects whether the
  environment can show graphics or play sound, and uses it when it can.
- **2026-11-30 — Graphics use a separate window.** Chosen over terminal
  graphics protocols (Kitty, Sixel, iTerm2) and Unicode block characters. A
  window gives exact pixels and colours, easy 60 frames per second, and works
  with every terminal, including macOS Terminal.app, which supports none of
  the protocols. It also keeps the debugger usable in the terminal beside the
  graphics. The costs: keyboard input moves to the window in graphics modes,
  there is no window over SSH or in CI, and the window libraries need a Cargo
  feature so static and cross-compiled builds still work.
- **2026-11-30 — Graphics without a display: the program fails to run.**
  Over SSH, in CI, on Linux without a display, or in a build without the
  window feature, a program that uses graphics exits with an error before it
  starts, naming the first graphics line. Nothing is drawn off-screen.
- **2026-11-30 — Audio uses `rodio`.** Chosen over `cpal` and `tinyaudio`
  (which would need a hand-written note queue and timing), game engines such as
  `kira` and SDL2 (far more than square waves need), and running system players
  (too slow, platform-specific). `rodio`'s sink queue matches GW-BASIC's
  background music queue, and vibe-basic generates the square wave itself. It
  is a Cargo feature, like the window backend, so static builds still work.
- **2026-11-30 — Sound without an audio device: no waiting by default.**
  Sound statements are silent and return at once by default. With
  `--gw-strict` they still take each note's duration, keeping the timing that
  GW-BASIC programs rely on.
- **2026-11-30 — Devices and events: a subset.** `STRIG`, `STICK`, `ON KEY`,
  `ON TIMER` and `ON STRIG` are implemented. `PEN`, `ON PEN`, `COM`, `ON COM`
  and `IOCTL` are not, and get no code to report them as unsupported.
- **2026-12-01 — `RENUM` option syntax: `--renum` or
  `--renum=new,old,inc`.** The value must follow `=`. Today's flags take
  their value as the next argument, which would make `--renum 100 prog.bas`
  ambiguous (start number or file name). The `=` form keeps GW-BASIC's
  argument order and empty-field defaults. Chosen over four separate flags
  (more to learn, different order from GW-BASIC) and guessing whether the next
  argument is numbers (a file named `100` would be misread).
- **2026-12-01 — `RENUM` keeps a one-level backup.** The original is copied
  to `<file>.bak` before the file is replaced, overwriting any earlier
  backup. The temporary-file rename already guards against a half-written
  file; the backup guards against a renumbering bug that breaks a reference,
  for programs not under version control.
- **2026-12-01 — `ON KEY` traps never fire without a keyboard.** In stream
  mode (stdin is a pipe or file) there are no physical keys, only characters.
  Treating escape sequences as key presses would need a rule for when a key
  "arrives": with a file all input is available at once, and a pipe needs a
  reader thread whose timing varies between runs. Never firing is simple and
  deterministic, matches the other no-device rules (no joystick means `STRIG`
  is never pressed), and trap logic is still tested with a fake key source.
  No bundled example or BCG program uses `ON KEY`. Firing from the stream can
  be added later without changing this behaviour for programs that don't use
  it.
- **2026-11-30 — Editor and direct-mode commands are not implemented,** and get
  no code to report them as unsupported. This includes `LLIST`.
- **2026-11-30 — `RENUM` is a command-line option.** It renumbers the program,
  saves it back to the source file, and then runs it.
- **2026-11-30 — `SHELL` is not implemented.**
- **2026-11-30 — Random numbers: entropy by default, fixed seed with
  `--gw-strict`.** vibe-basic keeps seeding from system entropy when there is
  no `--seed`, so games differ from run to run without needing `RANDOMIZE`.
  `--gw-strict` uses GW-BASIC's fixed start-up seed.
- **2026-11-30 — Function call versus array: follow GW-BASIC's rule.**
  GW-BASIC never has to guess. Every built-in function name is a reserved word,
  converted to a keyword token when the line is entered, so `FRE(0)` can only
  be a call and `FRE` can't be a variable or array name (`Syntax error`). Any
  other name followed by `(` is an array, auto-dimensioned to 10 on first use.
  User functions must start with the `FN` keyword, so `FNX(...)` is always a
  call, and an undefined one raises `Undefined user function`. Scalars and
  arrays are separate (`A` and `A(1)` are different variables). vibe-basic
  will reserve GW-BASIC's function names, raise a clear error for ones it
  hasn't implemented yet, and keep auto-dimensioned arrays for every other
  name.
- **2026-11-30 — `INKEY$` picks its input mode automatically.** If stdin is a
  terminal, `INKEY$` reads the real keyboard without waiting, as in GW-BASIC.
  Otherwise it reads the next character of input, with newline as `CHR$(13)`
  and `Input past end` when input runs out. This lets scripted input drive
  programs that wait for a key, and makes a wait loop at end of input fail
  instead of hanging. The same rules apply with `--gw-strict`.
- **2026-11-30 — Ctrl-C breaks into the debugger when there is one.** With
  `--debug`, Ctrl-C stops the program after the current statement finishes,
  exactly like `STOP`, and execution can be resumed. Without the debugger,
  Ctrl-C ends the program with the break message and exit status 130. A second
  Ctrl-C while a break is pending quits immediately.
- **2026-11-30 — Printer output: stdout by default, `--printer <path>` for a
  file.** `LPRINT`, `LPRINT USING` and files opened on `LPT1:` (M7) all go to
  the same destination. stdout keeps the output visible and easy to test. The
  file option gives clean, separate printed output, and is truncated at the
  start of each run. Control characters pass through unchanged. GW-BASIC raises
  a device error when no printer is attached; vibe-basic doesn't imitate that,
  even with `--gw-strict`.
- **2026-11-30 — Printer width follows GW-BASIC.** The printer wraps at 80
  columns by default, keeps its own column (`LPOS`), and
  `WIDTH "LPT1:", n` changes the width, with `255` turning wrapping off. This
  imitates 80-column paper and is separate from the screen's `--wrap-width`.
- **2026-11-30 — Use a screen buffer, built for animation.** vibe-basic keeps
  an in-memory screen buffer so `SCREEN()`, `CSRLIN` and `POS` work. On a
  terminal, a diff renderer writes only changed cells, in one write per frame,
  with flushes at natural frame boundaries (waiting for input, an empty
  `INKEY$`) and on a short timer. When stdout isn't a terminal, output stays
  exactly as today.
- **2026-11-30 — Screen size: the terminal's by default, 80 × 25 with
  `--gw-strict`.** On a terminal, the screen buffer and `LOCATE` limits use the
  full terminal size, so programs can use large screens. When stdout isn't a
  terminal, the size is 80 × 25. `--gw-strict` always uses GW-BASIC's 80 × 25
  and wraps the screen at 80 unless `--wrap-width` is given.
- **2026-11-30 — Delay loops run at full speed.** Empty loops such as
  `FOR D=1 TO 500: NEXT D` run as fast as vibe-basic can run them, as they do
  now. No throttle is added. Their speed already varied with the hardware
  GW-BASIC ran on; programs that need real timing can use `TIMER`.
- **2026-11-30 — Hardware statements are not implemented.** `PEEK`, `POKE`,
  `INP`, `OUT`, `WAIT`, `DEF SEG`, `DEF USR`, `USR`, `CALL`, `VARPTR`,
  `VARPTR$`, `BLOAD` and `BSAVE` get no implementation and no code to detect
  them and report them as unsupported. The statement forms fail to parse, as
  they do today (for example `WAIT 32,2` gives
  `Parse error: Expected '=' after variable in LET`). This includes
  `WAIT &H3DA, 8`, the vertical-retrace wait used by some animations. The
  function forms go on the M1 reserved-word list, so they also give a syntax
  error instead of acting as arrays. That is a list entry, not a feature
  check.
- **2026-11-29 — Missing jump targets stay run-time errors.** This is
  vibe-basic's current behaviour and matches GW-BASIC, so no flag is needed.
- **2026-11-29 — TAB and SPC follow GW-BASIC, from the source code.** Positions
  are 1-based; `TAB(0)` and negative arguments mean the leftmost column; if the
  cursor is already past the target, TAB moves to a new line first; a trailing
  TAB or SPC implies a semicolon. The `TABER` routine in `GIO86.ASM` takes
  priority over the manual's 1–255 range, because bcg programs use `TAB(0)`.
- **2026-11-29 — `--tab-size` and `--wrap-width` stay as vibe-basic
  extensions.** `TAB(n)` goes to column `n × tab-size`, with a default
  tab-size of 1, which is GW-BASIC's behaviour. The wrap width defaults to the
  terminal width, or 65535 when stdout is not a terminal. vibe-basic does not
  wrap at 80 by default, so that it works on large screens.
- **2026-11-29 — The test oracle is the manual, checked against the GW-BASIC
  source.** Expected outputs are written by hand and checked in, so CI doesn't
  need an emulator.

### Open

None at the moment.

---

## Findings

### 2026-11-29 — Run of the User's Reference examples (before this plan)

Extracted 213 example blocks from the 126 manual pages that have them, and ran
each one through vibe-basic.

- **18 examples match the manual exactly:** ABS, ASC, CHR$, CINT, FIX (×2),
  FOR…NEXT, GOSUB, LEFT$, LEN, LOG, MID$ (function), OCT$, PRINT, RIGHT$,
  SPACE$, SPC and STRING$.
- **Correct but the manual looks different:** INSTR, FOR…NEXT with `PRINT S;`,
  READ with comma zones, TAB(25), HEX$, and the GOTO/DATA loop. The HTML
  manual collapses runs of spaces, so its expected output is wrong; the column
  positions vibe-basic produces are correct.
- **Bugs in features vibe-basic supports:**
  - A `'` comment after a statement fails to parse. Only `: REM` works.
  - An unclosed string runs into the following lines (the NEW and INKEY$
    examples).
  - Bare `RND` is read as a variable equal to 0.
  - `&H`/`&O` literals: the `&` is skipped with a warning, so `&H5A00` becomes
    the variable `H5A00`.
  - Unknown functions (`FRE`, `PEEK`, `SCREEN()`) are treated as
    auto-dimensioned arrays and return 0.
- **Number formatting:** GW-BASIC prints singles with 7 significant digits and
  no leading zero (`.6931471`, `54.59815`); vibe-basic prints full f64
  (`0.6931471805599453`).
- **About 120 examples use statements vibe-basic doesn't implement** (graphics,
  file I/O, sound, hardware, editor commands, WHILE/WEND, SWAP, ON ERROR, and
  others). These are covered by M3–M12 or listed under "Not implemented".
- **The manual itself has problems:** typos (`INT(98. 89)`,
  `READ A, B, C,`), fragments with `.` lines for elided code, and direct-mode
  examples where the commands are mixed in with their output.
- **RANDOMIZE example 2 has an impossible output:** it shows `RND` returning
  `5.943847E+02`, but `RND` is always below 1.

### 2026-11-29 — Small probes of the current interpreter

- `7 MOD 3` prints ` 7  0  3`. `MOD` is not a keyword, so it is parsed as a
  variable and `PRINT` sees three items.
- `7\2` warns `skipping unknown character '\'` and prints ` 7  2`.
- `A% = 7.6 : PRINT A%` prints ` 7.6`; GW-BASIC prints ` 8`.
- `PRINT 1E20, 1/3` prints `100000000000000000000` and `0.3333333333333333`;
  GW-BASIC prints `1E+20` and `.3333333`.
- `PRINT USING "##.##";3.14159` raises no error. `USING` is read as a variable
  and its value prints as ` 0`, followed by the format string and the number.
- `ON n GOTO` works but is not listed in the README.
- A missing jump target is already a run-time error, as in GW-BASIC.
  `20 GOTO 999` prints `Runtime error: Line 999 not found  at line 2: 20 GOTO 999`
  and exits with status 1. `IF 0 THEN GOTO 999` runs without error, because
  the jump is never taken.
- The bcg corpus (102 programs): 101 parse. `superstartrek` fails on crunched
  code (`TO9`), which vibe-basic won't support (see
  [Decisions](#decisions)).
- Variable names and keywords are already case-insensitive, as in GW-BASIC.

### 2026-11-30 — Probes of current behaviour

Used to mark the **Breaking:** and **Strict:** tasks above.

- `PRINT 1/0: PRINT "AFTER"` stops with `Runtime error: Division by zero`.
- `A=5: A="X": PRINT A` prints `X` (no `Type mismatch`).
- `DIM A(5): DIM A(6)` raises `Array A already dimensioned`, and `A(11)` on an
  auto-dimensioned array raises `Subscript out of range: 11 (max 10)`.
- `DEF FNA(X)=X: DEF FNA(X)=2*X: PRINT FNA(3)` prints ` 6`.
- `PRINT FNX(1)` with no `DEF FNX` prints ` 0`. `PRINT FOO(2)` prints ` 0`
  (auto-dimensioned array, as in GW-BASIC).
- `70000 PRINT "BIG"` runs; line numbers are stored as `u32`.
- `STRING$(300,"X")` returns a 300-character string.
- `RND(1)=RND(0)` and `RND(-1)=RND(-1)` both print ` 0` (false).
- `100000 AND 3` prints ` 0`; `NOT 40000` prints `-40001`. Bitwise operators
  use 64-bit integers.
- String-function arguments: `SPACE$(-1)`, `LEFT$("ABC",-1)`,
  `RIGHT$("ABC",-1)`, `MID$("ABC",2,-1)` and `MID$("ABC",256)` return `""`;
  `SPACE$(256)` and `STRING$(256,65)` return 256 characters; `STRING$(2,256)`
  returns `ÿÿ`; `INSTR(256,"AB","B")` returns 0; `INSTR(0,…)` and
  `MID$("ABC",0)` already raise errors, with vibe-basic's own text.
- Non-integer arguments are truncated, not rounded: `SPACE$(2.6)` is 2 spaces,
  `STRING$(2.6,65.6)` is `AA`, `MID$("ABC",1.5,1)` is `A`.
- `LOCATE 99,99` raises `Illegal function call`.
- `INKEY$` is read as a string variable that is always `""`.
- Hardware statements (`WAIT 32,2`, `POKE 1,2`, `OUT 1,2`, `CALL X`,
  `BLOAD "F",0`, `DEF SEG=0`) fail to parse. The function forms (`PEEK(1)`,
  `INP(1)`, `VARPTR(A)`, `USR(1)`, `VARPTR$(A)`) return 0 or `""`.
- Reserved-word collisions: `examples/gosub.bas` uses a variable `BASE`, and
  `examples/pirate.bas` uses `AS` and `NAME$`. None of the 102 bcg programs use
  a GW-BASIC reserved word as a variable name.
