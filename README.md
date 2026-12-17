# Lambda λ

Less noise. More meaning.

Lambda emits Rust 2024 from .lm files. Rust handles types, ownership and execution. The latest Cargo milestone is v0.4.0. Project support on the working branch is experimental. There are no published releases.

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
lambda new hello --backend cargo
cd hello
lambda run
lambda test
```

Expect Hello, Lambda! and one passing smoke test. To uninstall use `cargo uninstall --root "$prefix" lambda`. No profile edits are necessary.

## Scope

See [syntax](docs/language.md), [CLI](docs/cli.md), [compatibility](docs/compatibility.md), [architecture](docs/architecture.md) and [evidence](docs/verification). The parser uses conservative line patterns and cannot recognize all Rust grammar. Inspect generated code for unusual nesting. Use braces for ambiguous constructs.

New projects prefer Blaze. Version 0.20261202.1 built, checked and ran the starter locally. Its test runner was denied socket and sandbox access. Select Cargo explicitly for tests. See [Blaze installation](https://ix.dev/blaze/install) for upstream information. No Blaze installer or redistribution is included.
