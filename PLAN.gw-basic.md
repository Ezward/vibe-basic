# GW-BASIC Compatibility Plan

Goal: make vibe-basic run GW-BASIC programs and produce the same output GW-BASIC
would. The reference is the GW-BASIC User's Reference
(http://www.antonis.de/qbebooks/gwbasman/) and, where the manual is vague,
Microsoft's published GW-BASIC source (https://github.com/microsoft/GW-BASIC).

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
- Record design choices under [Decisions](#decisions) and anything surprising
  under [Findings](#findings) as you go, with the date.

---

## Milestones

### M0: Compatibility test harness

A repeatable way to measure progress against the manual.

- [ ] Add `tests/gwbasic_manual.rs`. It runs the manual's runnable examples and
      compares each one against a checked-in expected output in
      `tests/gwbasic_expected/`, with `BLESS=1` to regenerate (same pattern as
      `tests/bcg_corpus.rs`).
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

These bugs make valid GW-BASIC programs fail to parse or parse wrongly.

- [ ] `'` comment after a statement: `10 X = 5 ' note`, `PRINT 5 ' note`,
      `GOTO 20 ' note`, `FOR I=1 TO 2 ' note`.
- [ ] An unclosed string literal ends at the end of its line. Today it runs into
      the following lines.
- [ ] `RND` with no argument is a function call, not a variable.
- [ ] `&H` hex and `&O` / `&` octal integer literals.
- [ ] `MOD` operator, with GW-BASIC precedence (between `\` and `+ -`).
- [ ] `\` integer division operator, with precedence between `* /` and `MOD`.
- [ ] `EQV` and `IMP` logical operators.
- [ ] Unknown characters are a `Syntax error`, not a warning that skips them.
- [ ] Calling an unknown function (for example `FRE(0)` or `PEEK(1)`) is an
      error, not an auto-dimensioned array. This needs a rule for telling a call
      apart from an array use; see [Decisions](#decisions).
- [ ] Keywords inside identifiers. GW-BASIC splits `FORI=1TO9`. Decide whether
      to support crunched code; see [Decisions](#decisions).
- [ ] Line numbers limited to 0–65529, with `Syntax error` outside that range.

### M2: Numeric types and number formatting

GW-BASIC has integer, single and double types. vibe-basic uses one f64 type for
every number.

- [ ] Integer (`%`) variables: 16-bit signed, rounded on assignment
      (`A% = 7.6` → `8`), `Overflow` outside -32768..32767.
- [ ] Single (`!`, and the default type) variables: f32 storage and arithmetic.
- [ ] Double (`#`) variables: f64. Literals with a `#` suffix, a `D` exponent,
      or more than 7 digits are double.
- [ ] Type-suffixed literals: `5%`, `1.5!`, `1.5#`.
- [ ] `DEFINT`, `DEFSNG`, `DEFDBL`, `DEFSTR` letter ranges.
- [ ] Number to text in `PRINT` and `STR$`: a leading space or `-`, a trailing
      space for `PRINT`, no leading `0` before `.`, 7 significant digits for
      single and 16 for double.
- [ ] Exponent form: `1E+20`, `1D+20`, and the switch points between plain and
      exponent form.
- [ ] `CINT`, `CSNG` and `CDBL` follow the type rules, and `CINT` gives
      `Overflow` outside the integer range.
- [ ] Integer operands for `AND`, `OR`, `XOR`, `NOT`, `\` and `MOD`, with
      `Overflow` outside -32768..32767.
- [ ] `Division by zero` and `Overflow` behave as GW-BASIC does: print the
      message, use machine infinity, and continue.
- [ ] `Type mismatch` when a string is assigned to a numeric variable, or a
      number to a string variable.
- [ ] `RANDOMIZE [n]` and `RANDOMIZE TIMER`. Keep `--seed` working.
- [ ] `RND(0)` repeats the last number and `RND(-n)` reseeds, as GW-BASIC does.
      Decide whether to copy GW-BASIC's exact generator; see
      [Decisions](#decisions).

### M3: Control flow

- [ ] `WHILE` … `WEND`, nested, with `WHILE without WEND` and
      `WEND without WHILE`.
- [ ] Confirm `ON n GOTO` has tests. It works but the README doesn't list it.
- [ ] `IF … THEN line ELSE line`, and `IF … GOTO line`.
- [ ] `ON ERROR GOTO line`, and `ON ERROR GOTO 0`.
- [ ] `RESUME`, `RESUME NEXT`, `RESUME line`.
- [ ] `ERROR n`, plus the `ERR` and `ERL` functions.
- [ ] `SWAP a, b`.
- [ ] `END` and `STOP` print `Break in nnn` as GW-BASIC does. Make this an option
      if it would break the debugger.
- [ ] `FOR` with a non-integer `STEP` and with `STEP 0`, and modifying the loop
      variable inside the loop, all match GW-BASIC.
- [ ] `NEXT` without a variable, and `NEXT I, J`.

### M4: Error messages

- [ ] Add a command-line flag (name to be chosen, for example `--gw-errors`)
      that switches error messages to GW-BASIC's text, such as
      `Subscript out of range in 20` and `Syntax error in 10`. Without the
      flag, the current messages stay unchanged. See [Decisions](#decisions).
- [ ] Map every runtime error vibe-basic raises today to a GW-BASIC error
      number, so that `ERR` (from M3) returns the right value.
- [ ] Missing jump targets. vibe-basic already reports them only when the jump
      runs, as GW-BASIC does (see [Findings](#findings)). Keep that and the
      current message, `Line 999 not found`, by default. With the GW-BASIC
      error flag, print `Undefined line number in 20` instead. Add tests for
      both modes, including a jump that is never taken
      (`IF 0 THEN GOTO 999`), which must not raise an error.

### M5: Strings and console I/O

- [ ] `LINE INPUT ["prompt";] a$`.
- [ ] `INPUT` matches GW-BASIC: `?Redo from start`, quoted strings containing
      commas, and `INPUT;`, which stays on the same line.
- [ ] `MID$(a$, n[, m]) = b$` statement.
- [ ] `PRINT USING` with the full set of format characters: `#`, `.`, `+`, `-`,
      `**`, `$$`, `**$`, `,`, `^^^^`, `!`, `&`, `\  \` and `_`.
- [ ] `WRITE` statement (comma-separated output with quoted strings).
- [ ] `?` as shorthand for `PRINT`.
- [ ] `INKEY$`, non-blocking. Decide what it does when stdin is not a terminal;
      see [Decisions](#decisions).
- [ ] `INPUT$(n)`.
- [ ] `POS(0)` and `CSRLIN`, using the column that `PRINT` already tracks.
- [ ] `WIDTH n`, which sets the wrap width at run time, and its interaction with
      `--wrap-width`.
- [ ] `LPRINT` and `LPRINT USING`. Decide where printer output goes; see
      [Decisions](#decisions).
- [ ] `DATE$`, `TIME$` and `TIMER`.
- [ ] `STR$`, `VAL`, `HEX$` and `OCT$` follow the M2 number rules.
- [ ] `SPACE$`, `STRING$` and `INSTR` edge cases (zero lengths, start past the
      end), with `Illegal function call` where GW-BASIC raises it.
- [ ] Strings longer than 255 characters give `String too long`.

### M6: Program and variable statements

- [ ] `OPTION BASE 0|1`.
- [ ] `CLEAR`. Its memory arguments are accepted and ignored.
- [ ] `TRON` and `TROFF`: print `[line]` before each line runs.
- [ ] `DEF FN` with string functions and typed parameters, and
      `Duplicate Definition` when a function is redefined.
- [ ] `DIM` errors: a dimension above 10 on an auto-dimensioned array, and
      redimensioning (`Duplicate Definition`).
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
- [ ] `EOF`, `LOF`, `LOC` and `FREEFILE`.
- [ ] Random-access files: `FIELD`, `LSET`, `RSET`, `GET #` and `PUT #`, using
      the existing `MKI$`/`CVI` family.
- [ ] `INPUT$(n, #f)`.
- [ ] File management: `KILL`, `NAME`, `FILES`, `MKDIR`, `CHDIR` and `RMDIR`.
- [ ] File errors: `File not found`, `Bad file number`, `Input past end` and
      `File already open`.
- [ ] Tests use temporary directories so they run in parallel and never touch
      the repo.

### M8: Screen

Text-mode screen control beyond `CLS`, `LOCATE` and `COLOR`.

- [ ] `SCREEN(row, col[, z])` function, which needs a screen buffer. Decide
      whether to keep one; see [Decisions](#decisions).
- [ ] `LOCATE` argument checks and `Illegal function call`.
- [ ] `COLOR` in text mode: the 16 foreground and 8 background colours, with
      blinking at foreground values of 16 and above.
- [ ] `VIEW PRINT top TO bottom` (text scrolling region).
- [ ] `KEY ON` and `KEY OFF`, accepted and ignored.
- [ ] `BEEP`, written as BEL (`\a`) to stdout.

### M9: Out of scope (decide stub or error)

These depend on PC hardware or the interactive editor. Each one needs a decision
to either parse it and do nothing, or raise a clear error. Record each choice
under [Decisions](#decisions).

- [ ] Graphics: `SCREEN` (statement), `PSET`, `PRESET`, `LINE`, `CIRCLE`,
      `DRAW`, `PAINT`, `PALETTE`, `VIEW`, `WINDOW`, `PMAP`, `POINT`, `PCOPY`,
      and graphics `GET`/`PUT`.
- [ ] Sound: `SOUND`, `PLAY`, `PLAY(n)`, and `ON PLAY`.
- [ ] Hardware: `PEEK`, `POKE`, `INP`, `OUT`, `WAIT`, `DEF SEG`, `DEF USR`,
      `USR`, `CALL`, `VARPTR`, `VARPTR$`, `BLOAD` and `BSAVE`.
- [ ] Devices and events: `PEN`, `STRIG`, `STICK`, `ON KEY`, `ON TIMER`,
      `ON COM`, `ON PEN`, `ON STRIG`, `COM`, and `IOCTL`.
- [ ] Editor and direct-mode commands: `AUTO`, `LIST`, `LLIST`, `DELETE`,
      `RENUM`, `EDIT`, `LOAD`, `SAVE`, `MERGE`, `NEW` and `RUN`. Some of these
      may fit the debugger REPL instead.
- [ ] `SHELL`.

---

## Decisions

Format: date, the decision, and why. Open questions are listed until they are
decided.

### Decided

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
- **2026-11-29 — Error messages: vibe-basic's by default, GW-BASIC's behind a
  flag.** vibe-basic keeps its current error messages and behaviour by default.
  A command-line flag switches to GW-BASIC's error text, so programs and tests
  that depend on it can still run. This replaces the open "error message
  format" question.
- **2026-11-29 — The test oracle is the manual, checked against the GW-BASIC
  source.** Expected outputs are written by hand and checked in, so CI doesn't
  need an emulator.

### Open

- **Number model (M2).** Either use real f32 storage for singles (exact
  GW-BASIC rounding, but programs written for vibe-basic's f64 lose precision),
  or keep f64 and format to 7 significant digits (close, not exact). Possibly
  add a `--gw-numbers` flag for the stricter behaviour.
- **Function call versus array (M1).** Either reserve every GW-BASIC function
  name, so `FRE(0)` is an error until it is implemented, or keep auto-dimensioned
  arrays for unknown names. GW-BASIC reserves all of them.
- **Crunched code (M1).** Support `FORI=1TO9`, where keywords have no spaces
  around them, or require spaces. Supporting it changes how identifiers are
  lexed (GW-BASIC finds keywords inside names, so `FORT` is `FOR T`).
- **RND generator (M2).** Copy GW-BASIC's exact generator so seeded programs
  produce the same numbers, or keep `StdRng`. Matching it would let bcg golden
  outputs be checked against real GW-BASIC.
- **Name of the GW-BASIC error flag (M4).** For example `--gw-errors`. This
  depends on whether other GW-BASIC behaviours get their own flags or share one
  `--gw` flag.
- **INKEY$ without a terminal (M5).** Return `""` every time, or read the next
  byte from stdin.
- **LPRINT destination (M5).** stdout, stderr, or a file named by a flag.
- **Screen buffer (M8).** Keeping a screen buffer is needed for `SCREEN()` and
  for `LOCATE` combined with `CSRLIN`. Without one, these functions only know
  the cursor position.
- **Hardware and graphics statements (M9).** Parse them and do nothing, or
  raise `Feature not available`. Doing nothing lets more programs run; an error
  is honest about the missing feature.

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
  others). These are covered by M3–M9.
- **The manual itself has problems:** typos (`INT(98. 89)`,
  `READ A, B, C,`), fragments with `.` lines for elided code, and direct-mode
  examples where the commands are mixed in with their output.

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
  code (`TO9`). See the crunched-code open decision.
- Variable names and keywords are already case-insensitive, as in GW-BASIC.
