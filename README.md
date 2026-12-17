# Lambda λ

Less noise. More meaning.

Lambda emits Rust 2024 from .lm files. Rust handles types, ownership and execution. Local Cargo builds only.

```rust
-- A complete hello.lm
fn main():
    println!("Hello, Lambda!");
```

## Try the working branch

Use Rust 1.100.1 with Cargo. Local tests cover Apple Silicon macOS. From the repository root run

```sh
cargo build --release --locked
target/release/lambda emit examples/hello.lm
prefix=$(mktemp -d)
cargo install --path . --locked --root "$prefix"
export PATH="$prefix/bin:$PATH"
cd "$prefix"
lambda new hello
cd hello
lambda run
lambda test
```

Expect Hello, Lambda! and one passing smoke test. To uninstall use `cargo uninstall --root "$prefix" lambda`. No profile edits are necessary.

## Scope

See [syntax](docs/language.md), [CLI](docs/cli.md), [compatibility](docs/compatibility.md), [architecture](docs/architecture.md) and [evidence](docs/verification). The parser uses conservative line patterns and cannot recognize all Rust grammar. Inspect generated code for unusual nesting. Use braces for ambiguous constructs.

