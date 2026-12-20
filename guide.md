# Learning Lambda

**Lambda 0.9.2.1** · [Language and CLI reference](docs.md) · [Repository](README.md)

Build a small command-line tool that reads scores, rejects invalid input, and reports how many scores passed. Along the way you'll use indentation, expressions, borrowing, pattern matching, modules, and tests.

Lambda translates UTF-8 `.lm` files into Rust 2024. Cargo builds the program. Rust checks types and ownership, so you can use standard Rust types, methods, macros, and crates throughout this guide.

## 1. Start a project

Check your installation in a terminal.

```sh
lambda --version
lambda doctor
```

This guide uses Lambda 0.9.2.1 and Rust 1.100.1. If you need the CLI, see [installation](docs.md#installation). From a directory where you keep projects, run the following commands.

```sh
lambda new scores
cd scores
lambda run
```

The starter prints `Hello, Lambda!`. Open **`src/main.lm`** in your editor. Lambda keeps generated Rust in the hidden `.lambda/rust/` directory. Your source directory contains just `main.lm`.

## 2. Return a value

Replace the contents of `src/main.lm` with this program.

```rust
fn passed(score: u32) -> bool
    score >= 60

fn main()
    let score = 72
    println!("{score} passed: {}", passed(score))
```

Run `lambda run`. You should see `72 passed: true`. Change `72` to `59` and run it again.

The indented line belongs to `passed`. Its last expression supplies the return value. The next function starts at the left margin, closing the first body. Inside `main`, the newline ends the binding and `println!` uses Rust's normal macro syntax.

Run `lambda emit src/main.lm` to inspect the Rust without writing a file. For the original score, the output is equivalent to this Rust program.

```rust
fn passed(score: u32) -> bool {
    score >= 60
}

fn main() {
    let score = 72;
    println!("{score} passed: {}", passed(score))
}
```

**Try a deliberate mistake.** Add a semicolon after `score >= 60` in the Lambda source and run `lambda check`. Rust expects a `bool`, but the semicolon discards the comparison and leaves the function returning unit, written `()`. Remove the semicolon before continuing.

## 3. Borrow a collection

Replace `src/main.lm` with a version that counts several scores.

```rust
fn count_passes(scores: &[u32]) -> usize
    let mut count = 0
    for &score in scores
        if score >= 60
            count += 1
    count

fn main()
    let scores = [59, 60, 72]
    let passed = count_passes(&scores)
    println!("{passed} of {} passed", scores.len())
```

Run `lambda run` and expect `2 of 3 passed`.

- `&[u32]` borrows a slice. The caller can still use `scores` after the call.
- `for &score` copies each integer out of the borrowed slice.
- Bindings are immutable by default. Only `count` needs `mut`.
- The final `count` aligns with the loop header, so it runs once after the loop.

## 4. Separate the scoring rules

Create **`src/scoring.lm`** with the following contents. The next Lambda build picks it up automatically.

```rust
-+ Parse a whole-number score between 0 and 100 inclusive.
pub fn parse_score(text: &str) -> Option<u32>
    let score = text.parse::<u32>().ok()?
    if score <= 100
        Some(score)
    else
        None

pub fn count_passes(scores: &[u32]) -> usize
    let count =
        scores.iter()
            .filter(|&&score| score >= 60)
            .count()
    count

#[test]
fn boundaries()
    assert_eq!(parse_score("100"), Some(100))
    assert_eq!(parse_score("101"), None)
    assert_eq!(parse_score("oops"), None)
    assert_eq!(count_passes(&[59, 60]), 1)
```

`parse` returns a Rust `Result`. Calling `.ok()` converts a parse failure to `None`, and `?` returns that `None` from the function. The remaining branch checks the upper bound.

The iterator chain is one expression spread over several lines. The closure receives a reference to an iterator item, which is itself a reference to a score. The pattern `&&score` extracts the integer for comparison.

## 5. Read arguments and handle errors

Replace **`src/main.lm`** with the final program.

```rust
mod scoring
use scoring::{count_passes, parse_score}

fn main()
    let mut scores = Vec::new()
    for text in std::env::args().skip(1)
        match parse_score(&text)
            Some(score) => scores.push(score)
            None =>
                eprintln!("Invalid score: {text}")
                std::process::exit(2)

    if scores.is_empty()
        println!("Usage: scores SCORE ...")
        return

    let report =
        let passed = count_passes(&scores)
        let total = scores.len()
        format!("{passed} of {total} passed")
    println!("{report}")
```

`mod scoring` loads the module you just created. Each `match` arm handles one possible result. The `None` arm contains two statements, so its body is indented. The initializer for `report` also contains several statements. Its last expression returns the formatted string.

Run each command from the `scores` directory. The `--` separates Cargo options from the arguments passed to the program.

| Command | Expected behavior |
|---|---|
| `lambda run -- 59 60 72` | Prints `2 of 3 passed` |
| `lambda run` | Prints `Usage: scores SCORE ...` |
| `lambda run -- 75 oops` | Writes `Invalid score: oops` to standard error and exits with code 2 |
| `lambda test` | Runs `scoring::boundaries` and the starter smoke test |
| `lambda build --release` | Builds the optimized executable in `target/release/` with Cargo's default target directory |

## 6. Inspect a change

Raise the passing threshold to 70 in `src/scoring.lm`. Run `lambda test`. The boundary test should fail because it still expects 60 to pass. Change its input pair to `[69, 70]` and run the tests again. The sample `59 60 72` now has one passing score.

When a change surprises you, inspect `lambda emit src/scoring.lm` first. Check the location of the braces and the last expression in each block. Then use `lambda check` for type and borrowing diagnostics.

Continue with [block and expression rules](docs.md#blocks-and-expressions), [the CLI table](docs.md#command-reference), or the repository's [control-flow examples](tests/flow/control.lm).
