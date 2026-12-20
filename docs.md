# Lambda 0.9.2.1 reference

[Guide](guide.md) · [Installation](#installation) · [Syntax](#syntax-at-a-glance) · [Blocks](#blocks-and-expressions) · [Data](#data-and-ownership) · [Flow](#control-flow) · [Modules](#modules-and-traits) · [Comments](#comments-and-documentation) · [CLI](#command-reference) · [Diagnostics](#diagnostics-and-recovery)

Lambda translates `.lm` source into Rust 2024. Rust defines types, ownership, lifetimes, trait resolution, and runtime behavior. Cargo manages packages and builds. A Lambda program can use Rust's standard library and third-party crates directly.

For a first project, follow [Learning Lambda](guide.md). For the layout grammar, see [language.md](docs/language.md). Each Rust-highlighted example below is a complete Lambda program you can put in `src/main.lm`.

## Installation

The locally verified configuration is Apple Silicon macOS with Rust and Cargo 1.100.1. From a trusted checkout of this repository, install the CLI into Cargo's configured installation root.

```sh
cargo install --path . --locked
lambda --version
lambda doctor
```

The version command should print `lambda 0.9.2.1`. If your shell cannot find the executable, check whether Cargo's binary directory is on `PATH`. The usual location is `$HOME/.cargo/bin`. To remove this installation, use `cargo uninstall lambda`.

For an isolated temporary installation, see the [README](README.md#try-the-working-branch). The [installation notes](docs/installation.md) cover local archives and verification. The archive is unsigned. See [release evidence](docs/verification/v0.9.2.1.md) for tested versions and scope.

## Syntax at a glance

| Construct | Lambda spelling | Effect |
|---|---|---|
| Immutable binding | `let n = 3` | Infers a type |
| Mutable binding | `let mut n: i32 = 3` | Allows reassignment |
| Deferred initialization | `let n: i32`, then `n = 3` | Rust checks initialization before use |
| Shared or exclusive borrow | `&value`, `&mut value` | Borrows according to Rust's rules |
| Function | `fn double(x: i32) -> i32 { x * 2 }` | Returns the final expression |
| Empty definition | `fn empty() {}` | Supplies an empty body |
| Closure | `let double = \|x: i32\| x * 2` | Creates a callable value |
| Record | `Point { x: 1, y: 2 }` | Constructs a value or matches a pattern |
| Import group | `use std::collections::{HashMap, VecDeque}` | Imports existing Rust names |
| Attribute | `#[derive(Debug, Clone)]` | Applies to the following item |
| Macro | `vec![1, 2, 3]` | Preserves the macro's token tree |
| Error propagation | `let n = text.parse::<u32>()?` | Propagates failure from a compatible function |

## Blocks and expressions

Use spaces for indentation. Four spaces per level is the convention in these examples. The first line of an implicit body establishes its column. Dedent to an enclosing column to close it. Blank and comment-only lines do not establish a body.

A logical newline ends a complete statement. A physical newline can continue an unfinished expression. An expression at the end of a block supplies its value unless a semicolon discards it.

```rust
fn main()
    let a =
        42;
    let b =
        let increment = 1
        a + increment
    let c = {
        let _ = b
        b + 1;
    }
    assert_eq!((a, b, c), (42, 43, ()))
```

| Initializer | How Lambda reads it |
|---|---|
| One expression after `=` | A continuation. The semicolon after `42` terminates the binding. |
| A leading declaration or several statements at the same body column | An implicit block. The final expression supplies the value of `b`. |
| An explicit block | The inner semicolon discards `b + 1`, so `c` is unit. |

Keep semicolons that separate statements on one line or belong to Rust syntax, such as `[u8; 4]` and `[0; 4]`. Explicit statement semicolons and older headers ending in `:` remain accepted.

### Delimiters and continuations

- **Parentheses and brackets** group parameters, calls, tuples, arrays, and indexing expressions. Preserve the commas and delimiters.
- **Executable braces** can contain indented blocks. An indented block can also contain explicit braces.
- **Structural braces** delimit record fields, patterns, and import groups. Keep Rust's separators.
- **Macro and attribute bodies** use their own Rust token grammar. Use explicit Rust punctuation and Rust comments inside them.

```rust
fn main()
    let points = [(1., 2.0f32), (4., 1.0f32)]
    let total: f32 =
        points.iter()
            .map(|point| {
                if point.0 > point.1
                    point.0 - point.1
                  else
                    0.
            })
            .sum()
    assert_eq!(total, 3.)
```

In `1.` the dot belongs to a float. In `point.0` it selects a tuple field. A leading `.map` continues a method chain. Ranges use `..` for an exclusive end and `..=` for an inclusive end.

## Data and ownership

Use Rust primitives, literals, arrays, tuples, slices, structures, enums, and unions. Fields and variants follow Rust's comma rules. A unit struct such as `struct Marker`, a tuple struct such as `struct Id(u32)`, and a braced struct such as `struct Empty {}` have different constructors.

```rust
#[derive(Debug, Clone, Copy)]
struct Point
    x: i32,
    y: i32,

enum Event
    Move(Point),
    Reset,

fn apply(point: &mut Point, event: Event)
    match event
        Event::Move(next) => *point = next
        Event::Reset => *point = Point { x: 0, y: 0 }

fn main()
    let mut point = Point { x: 1, y: 2 }
    let next = Point { x: 7, ..point }
    apply(&mut point, Event::Move(next))
    let Point { x, y } = point
    assert_eq!((x, y), (7, 2))
    apply(&mut point, Event::Reset)
    assert_eq!(point.x, 0)
```

`..point` fills omitted fields from the original value. Here the fields are integers and can be copied. With owned fields such as `String`, an update may move a field. Rust checks whether later uses are valid.

Use `Vec`, `HashMap`, `String`, `Option`, `Result`, `Box`, and other Rust types with their normal constructors and methods. Lambda adds no collection API or runtime.

## Control flow

An `else` can align with its `if` or sit at a consistent intermediate column between the header and its body. Finish multiline conditions before opening the body. Both a brace on the following line and an indented body are supported.

```rust
fn classify(value: Option<i32>) -> &'static str
    if let Some(n) = value
        && n > 0
    {
        "positive"
    } else if value == Some(0) {
        "zero"
    } else {
        "negative or missing"
    }

fn main()
    let mut sum = 0
    for n in 0..=5
        if n == 0
            continue
        if n > 3
            break
        sum += n
    assert_eq!(sum, 6)
    assert_eq!(classify(Some(sum)), "positive")
```

Use `match` for patterns. A single expression can follow `=>` directly. Indent several statements beneath `=>` to form an arm body. Lambda supplies required arm separators. Rust checks exhaustiveness.

```rust
fn doubled(text: &str) -> Result<i32, std::num::ParseIntError>
    let n = text.parse::<i32>()?
    Ok(n * 2)

fn main()
    let result = match doubled("21")
        Ok(n) =>
            let label = "answer"
            format!("{label} = {n}")
        Err(e) => e.to_string()
    assert_eq!(result, "answer = 42")
```

`while`, `while let`, `loop`, `break`, `continue`, `return`, and labels keep their Rust meanings. A `let … else` failure body must leave the current flow, for example with `return`. See the [control-flow fixture](tests/flow/control.lm) for labeled blocks, conditional chains, and async examples.

## Modules and traits

A module with an indented body is inline. A bodyless `mod scoring` loads a sibling module, as shown in the [guide](guide.md#4-separate-the-scoring-rules). Visibility modifiers, receiver types, generics, lifetime parameters, and trait bounds use Rust syntax.

```rust
mod geometry
    pub trait Area
        fn area(&self) -> u32

    pub struct Square(pub u32)

    impl Area for Square
        fn area(&self) -> u32
            self.0 * self.0

use geometry::{Area, Square}

fn measure<T>(shape: &T) -> u32
where
    T: Area,
{
    shape.area()
}

fn main()
    assert_eq!(measure(&Square(4)), 16)
```

The trait method is a declaration. Its implementation has a body. Use explicit `{}` to define an empty method. See [contextual examples](tests/contextual/items.lm) for associated types, constants, and const generics.

Function modifiers such as `pub`, `const`, `async`, and `extern "C"` retain their Rust meanings. An async function produces a future. Choose an executor in your Rust dependencies when you need one. Lambda does not start an executor automatically.

## Comments and documentation

| Purpose | Lambda | Emitted Rust |
|---|---|---|
| Line comment | `++ text` | `// text` |
| Nested block comment | `++- text -++` | `/* text */` |
| Outer line documentation | `-+ text` | `/// text` |
| Outer block documentation | `-++ text ++-` | `/** text */` |
| Inner line documentation | `+- text` | `//! text` |
| Inner block documentation | `+-+ text +-+` | `/*! text */` |

Outer documentation describes the next item. Inner documentation describes the enclosing crate or module and belongs before its items. Start documentation on its own line after optional indentation. This keeps `x+-y` arithmetic.

```rust
+- Small arithmetic examples.
+-+ The module uses signed integers. +-+

-+ Return the difference between two values.
-++ Both arguments are measured in the same units. ++-
fn difference(x: i32, y: i32) -> i32
    ++- An ordinary comment.
        ++- A nested comment. -++
    -++
    x+-y

fn main()
    let answer = difference(7, 2) ++ five
    assert_eq!(answer, 5)
```

Rust comments also work. Legacy `--` and `{- … -}` remain comment markers. Write `x - -y` and `{ -1 }` with spaces to keep the minus signs unambiguous. String and character literals preserve their contents.

## Command reference

Run project commands from the Cargo package or workspace root. Uppercase names below are placeholders. Choose one optional target flag when creating a project.

| Command | Behavior |
|---|---|
| `lambda --version`, `lambda --help` | Print the CLI version or command summary |
| `lambda doctor` | Show Cargo and Rust compiler versions |
| `lambda new PATH` | Create a binary package, starter source, smoke test, and lockfile |
| `lambda new PATH --lib` | Create a library package. Use `--bin` for an explicit binary target. |
| `lambda init [PATH]` | Initialize a starter in an empty directory or mark an existing package. Existing Rust stays in place. |
| `lambda emit FILE.lm` | Print generated Rust to standard output |
| `lambda emit FILE.lm --out FILE.rs` | Write a new file. An existing destination is refused. |
| `lambda emit` | Refresh project outputs without compiling |
| `lambda check`, `lambda build` | Generate Rust, then check or build with Cargo |
| `lambda run -- ARG …` | Generate, build, and pass arguments to the application |
| `lambda test` | Generate and run Cargo tests |
| `lambda add CRATE`, `lambda remove CRATE` | Delegate dependency changes to Cargo |
| `lambda update` | Ask Cargo to update dependencies |
| `lambda clean` | Clean Cargo build artifacts. Generated source files remain. |
| `lambda emit --out NEW_DIR` | Export a supported standalone package to a new directory |

Use `lambda build --locked` to require the existing dependency resolution or `lambda build --release` for an optimized build. Avoid flags that switch manifests or project roots. For a workspace, list explicit relative member paths in `Cargo.toml`. Lambda generates members marked by `Lambda.toml` before Cargo selects packages.

### Source files and export

Lambda scans `src/`, `tests/`, `benches/`, and `examples/`. A source such as `src/scoring.lm` generates `.lambda/rust/src/scoring.rs`. Track Lambda sources, manifests, and handwritten Rust. Ignore `.lambda/` and `target/`. New projects include both rules.

Lambda manages Cargo target paths in `Cargo.toml` for binaries, libraries, integration tests, examples, and benchmarks. Keep these entries when committing the manifest. Run `lambda build` after cloning or editing to regenerate the hidden tree. A plain Cargo invocation uses the most recently generated files and cannot translate changes to `.lm` on its own.

**Upgrading an existing project.** Run `lambda emit` or any Lambda build command from the package root. Lambda checks old generated siblings against their header and the recorded digest. It retires verified copies after installing the hidden outputs and manifest changes. It leaves handwritten Rust and edited files alone. Keep the old `.lambda/` registry until migration completes. Review any old per-file ignore rules afterward.

Native modules and assets remain in place. The hidden tree uses relative symbolic links for these inputs. The original package root, lockfile, build scripts, and Cargo target directory remain in use. Explicit Rust exports still produce ordinary visible Rust files.

To export the [guide project](guide.md), run these commands from `scores/` with a fresh destination.

```sh
lambda emit --out ../portable
cd ../portable
cargo run --locked -- 59 60 72
```

Export requires a standalone package with `Cargo.lock`. Workspace manifests, path dependencies, and local `.cargo` configuration are refused. The export includes the manifest, lockfile, optional `build.rs`, and nonhidden `.rs` and `.txt` files in scanned roots. Review the contents before sharing. Check other assets and custom layouts separately.

## Diagnostics and recovery

| Symptom | What to check |
|---|---|
| Unexpected indentation or inconsistent dedent | Align sibling statements. Check whether the previous expression still needs an operand or delimiter. |
| Missing block body | Complete the header, then indent the body or use explicit braces. Use `{}` for an empty definition. |
| Expected a value but found `()` | Look for a semicolon after the final expression of a function, closure, or initializer block. |
| Unterminated comment | Compare the opening marker with its matching closing marker. Ordinary and outer documentation blocks use opposite pairs. |
| Collision or edited output | Preserve both files. Compare the existing Rust with `lambda emit FILE.lm`. Check the generation registry before moving anything. |

Lambda tracks generated files in `.lambda/v2`. It refuses to overwrite an unrecognized or edited Rust file. If a handwritten file occupies the intended path, give the Lambda module a different name. If the conflicting file is a reviewed, backed-up generated copy, move it outside the scanned roots and run `lambda emit` again.

Default `check` and `build` add Lambda locations for direct primary spans when the generated file still matches its source. Macro expansions, custom message formats, `run`, and `test` can show Rust locations. Inspect the emitted Rust for ambiguous syntax. Use explicit grouping for complex bounds or continuations the parser cannot resolve.

For implementation details, see [architecture](docs/architecture.md), [compatibility](docs/compatibility.md), and [the conformance suite](tests/conformance.rs).
