# Lambda (λ) — Implementation directive for Codex
**Target:** v0.1.0 through v0.9.0 in one continuous engineering session  
**Project directory:** `$HOME/Workspace/lambda`  
**Language:** Rust | **Executable:** `lambda` | **Source:** `.lm`  
**Mission:** Less noise. More meaning.

## 1. Objective and operating contract

You are the implementation engineer. Create the actual working Lambda repository at the specified path on the user's machine. Do not merely propose code, create a skeleton, or stop after the first working example. Implement, compile, execute, test, correct, and document each successive version. The immediate goal is a usable tool today; the final goal is a verified v0.9.0 release candidate. Never claim readiness merely because the desired version was reached.

Lambda is Haskell-flavored Rust: a reversible source-to-source syntax layer that removes visual noise, gives indentation structural meaning, and improves the readability and enjoyment of code. Rust remains the semantic foundation. Lambda has no separate runtime, type system, borrow checker, package registry, or compiler backend. Its future ecosystem favors composition, transformation, immutability, functional core/procedural shell, the Unix philosophy and, for applicable procedural code, NASA's Power of Ten. Purity is not a language requirement. Unsafe is strongly discouraged. Do not implement functional libraries or effect systems now.

Keep this implementation deliberately small. Use standard Rust and carefully selected Rust-native crates; no third-party C/C++ wrappers or non-Rust application components. Normal platform toolchains, official compilers and linkers are infrastructure, not Lambda dependencies. Installer scripts and CI configuration may use the platform-native scripting/configuration required to install or exercise the Rust executable. Forbid unsafe in first-party Rust with `#![forbid(unsafe_code)]`. Do not prohibit ordinary projects from using stable Rust features, including unsafe, through the normal Rust compiler.

### Initial inspection

- Resolve the actual home path. Create `$HOME/Workspace/lambda` only if missing; inspect existing contents and preserve user work. If the session cannot reach the user's intended machine, report that rather than pretending a sandbox path is the user's home.
- Inspect available Rust, Cargo, rustfmt, Clippy, Blaze, OS, architecture, filesystem behavior, Git availability, and network constraints. Record versions and outcomes.
- Use a pinned stable Rust toolchain verified on the host, edition 2024 if supported, and a committed Cargo.lock for the CLI. Select a realistic MSRV and actually check it.
- Use Git locally for version checkpoints; initialize only if appropriate. Do not push, publish, create a remote, change existing global Git settings, or invent a GitHub owner. Do not detach current work or reset user changes.
- Maintain `AGENTS.md` with engineering constraints, `docs/implementation.md` with this plan, `docs/progress.md` with durable checkpoints, and `CHANGELOG.md` with verified version history.

## 2. Autonomous release loop (mandatory)

Execute v0.1.0, v0.2.0, ... v0.9.0 in order. Do not publish v1.0.0.

For each version:
1. Read the current repository and previous evidence. Identify requirements, risks, and testable acceptance criteria.
2. Write failing tests for new behavior and regressions before or alongside implementation.
3. Implement the smallest correct change; reuse working infrastructure.
4. Compile the CLI with canonical Cargo/rustc. Exercise the actual binary as a subprocess, not merely library mocks.
5. Run the complete accumulated test suite, including relevant real fixture compilation and runtime checks. Run formatting, linting, release build and dependency checks as applicable.
6. Diagnose each failure, fix root causes, add a regression, and repeat. Do not weaken assertions, delete failing tests, use fake outputs, or suppress warnings to pass a gate. Time-bound individual subprocesses and guard against hanging tests; distinguish infrastructure failures from defects.
7. Inspect the work against the version's acceptance criteria. Record commands, exit codes, toolchain versions, OS/architecture, test counts, artifacts, limitations, and any skipped checks with reasons in `docs/verification/v0.X.0.md`. Keep real logs or reproducible commands; never manufacture evidence.
8. Only when all required gates pass, set the crate version, regenerate the lockfile correctly, update the changelog, rerun locked verification, and checkpoint the version with a local commit/tag if available and safe. If blocked, record the last verified version and blocker; do not label the next version complete.
9. Begin the next version automatically. Preserve all previous behavior and tests.

Default verification commands (adjust supported feature/target flags to actual scope):
```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo build --release --locked
```
Run the actual tests, not just compilation. Where feature combinations exist, test supported combinations. For release verification repeat on a clean checkout and fresh target directory. Blaze's affected-test cache may accelerate iteration, but cannot replace full canonical testing. Run the full Blaze selected suite using its verified current CLI (official documentation at time of writing shows `blaze test -- --run-all`). A missing external tool is not a successful test.

## 3. Language contract

Only three syntax changes:
1. A recognized line-ending colon introduces an indented Rust block; lower to an opening brace and close on dedentation/EOF.
2. `--` introduces a line comment, lowered to `//`.
3. `{- ... -}` introduces a nestable multiline comment, lowered safely to Rust comments.

Semicolons, commas, type annotations, paths, generics, lifetimes, operators, attributes, macro calls, references, ownership and all Rust semantics remain unchanged. Never invent a semicolon, comma, return, implicit clone or conversion. Retain native Rust delimiters and native comments as escape hatches. Plain .rs files must never be transformed. No Haskell-style function application, lazy evaluation, implicit currying, pipe operator or special core/shell keywords. Four spaces is the style convention. Reject tabs in significant Lambda block indentation (not in literals or untouched native files); preserve legitimate continuation indentation.

Example:
```rust
-- Domain model
#[derive(Debug, Clone, Copy)]
enum Action:
    Increment,
    Reset,

fn update(state: u64, action: Action) -> u64:
    match action:
        Action::Increment => state + 1,
        Action::Reset     => 0,

fn main():
    let state = update(0, Action::Increment);
    println!("{state}");
```

Generated Rust:
```rust
// Domain model
#[derive(Debug, Clone, Copy)]
enum Action {
    Increment,
    Reset,
}

fn update(state: u64, action: Action) -> u64 {
    match action {
        Action::Increment => state + 1,
        Action::Reset     => 0,
    }
}

fn main() {
    let state = update(0, Action::Increment);
    println!("{state}");
}
```

### Translation details

- Reuse a maintained Rust-native lexical implementation if it handles source offsets and current stable Rust. Otherwise implement a narrow, thoroughly tested lexer. No regex-only or blind text substitution. Preserve original byte spans, trivia, newline style and UTF-8. Support an explicitly documented Rust edition range.
- Track actual Rust delimiter nesting separately from Lambda blocks. Ignore strings (escaped, raw, byte, raw byte, C/raw C as supported), character literals vs lifetimes, comments (nested Rust comments), attributes and macro token trees. Preserve macro interiors as native Rust tokens, including `macro_rules!` and nested invocations. Do not rewrite macro DSLs. Native braces within Lambda blocks must be preserved.
- Recognize block header contexts for functions (including async, pub, qualifiers, generics and where clauses), named-field structs, enums, traits, impls, inline modules, if/else if/else, match, for, while, loop. Extend only to unambiguous contextual cases with tested lowering (e.g. closure bodies, async blocks, match arm blocks and struct construction). Use native braces for empty blocks, unsupported or ambiguous forms, or difficult nested mixtures. Document exact grammar and examples; do not promise all possible Rust blocks are convertible.
- A trailing standalone colon is necessary but insufficient: reject or preserve types, labels, bounds, struct field annotations, `::` and other Rust syntax according to context. Use a conservative context recognizer; if ambiguous, issue a precise diagnostic and recommend native braces. Never silently turn an ordinary type annotation into a block.
- Track header and body indentation, explicit-delimiter depth, and continuation state. On encountering a valid colon, replace it with an opening brace and require an indented nontrivia body. Comments and blank lines do not close blocks. At dedentation close only the relevant blocks, before the next tokens; at EOF flush valid blocks, error on missing body. Handle else attachment, multiline headers, method chains, expressions and delimiters without moving code across scope boundaries. Closing a block must not insert punctuation other than its closing brace.
- Preserve user punctuation; when a block expression needs a semicolon/comma, document a legal form (for example a dedented semicolon after a match assignment), or require native syntax. Do not infer punctuation.
- Lambda comment recognition applies outside protected lexical states only. Reserve adjacent `--` for comments in Lambda code; write subtraction/negation as `x - -y` or `x - (-y)`. Rust block and line comments remain valid. Support nested Lambda comments. Safely lower arbitrary comment content including embedded Rust comment closers/openers without exposing executable text; document any necessary delimiter escaping. Preserve newline count where practical. Optional `-- |` and `-- !` map to Rust outer/inner doc comments only when explicitly specified and tested; ordinary Rust doc comments remain supported.
- A .lm file with native syntax is supported subject to the reserved Lambda comment tokens; do not claim byte-for-byte passthrough of every possible Rust file under .lm. Every .rs file stays native.
- Preserve scope, evaluation order, drops, macro expansion, tail-expression semantics and return values. Compiler acceptance is not sufficient proof of equivalence. Test runtime behavior.
- Record output-to-input byte ranges, including inserted delimiters. For ambiguous diagnostics show the original compiler output and generated path; do not invent source locations.

## 4. Architecture

Keep the implementation small: one Rust package/library plus binary initially.
```text
lambda/
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  AGENTS.md
  README.md
  CHANGELOG.md
  SECURITY.md
  CONTRIBUTING.md
  LICENSE (only after license choice is authorized)
  src/
    lib.rs
    main.rs
    lexer.rs
    transform.rs
    diagnostics.rs
    project.rs
    backend.rs
  tests/
    fixtures/
    integration/
  examples/
  docs/
    implementation.md
    language.md
    architecture.md
    cli.md
    installation.md
    compatibility.md
    progress.md
    verification/
  scripts/
  .github/workflows/
```

The exact module decomposition may be simplified. Expose a deterministic public transformation API:
```rust
pub fn transpile(source: &str) -> Result<TranspiledSource, Vec<Diagnostic>>;
```
Result includes generated source and source map. No filesystem, process, or network access inside the transformation core. Procedural shell handles paths, manifest discovery, Cargo/Blaze invocation and diagnostics. Invoke subprocesses with argument arrays, not interpolated shell commands. Keep dependencies small. Audit transitive licensing, security and implementation language; report unavoidable toolchain boundaries separately. Do not silently add native-code libraries to the Lambda executable.

## 5. Project creation and generated files

Default project creation uses Cargo's project conventions and a single canonical Cargo.toml and Cargo.lock, with Blaze configured automatically.

```sh
lambda new hello
cd hello
lambda run
lambda test
```

Default binary project:
```text
hello/
  Cargo.toml
  Cargo.lock       # generated as soon as dependencies are resolved
  Lambda.toml      # Lambda build preference, not a dependency manifest
  src/
    main.lm
  tests/
    smoke.lm       # if useful for proving starter-project tests
  .gitignore
  README.md
  .lambda/        # local generation state (ignored)
  target/         # ignored
```

Implementation decision for shortest reliable path: keep generated .rs counterparts in their normal Cargo-discoverable paths beside .lm files. This avoids copying or rewriting project manifests, external path dependencies, workspace layout, build.rs, relative assets, CARGO_MANIFEST_DIR and Cargo working directories. Source of truth is .lm. Conventional Rust files coexist and stay untouched. A generated .rs is a derived artifact, not a second authoring source. Adopt a straightforward safe ownership protocol:
- Store a versioned generation registry with normalized relative path, source path and last emitted content digest. Never trust a registry entry blindly: verify path containment and file state. Refuse symlink/path traversal escapes. Don't follow symlink directories in generation.
- Check every output destination before generation. Without matching ownership evidence, an existing .rs is a collision; if an owned file was edited manually, report it and refuse to overwrite/delete it. Never adopt by filename alone. Prevent case-fold collisions and detect concurrent generation with an appropriate platform-safe lock. Use atomic replacement where supported, stage changes, fail safely on interrupted writes, and test recovery. Never perform destructive cleanup by recursive pattern.
- Regenerate only changed files; retain stable paths and timestamps for unchanged outputs so incremental compilation is effective. Prune stale generated files only when ownership and digest match; otherwise report conflict. Do not allow obsolete generated files to silently compile after source deletion. Update registry after successful generation with crash-safe recovery.
- Discover explicit package source roots/targets and relevant .lm files under supported project locations, including library, binary, tests, examples and benches as implemented. Native dependency projects are not transformed by default. Handle Cargo workspaces by identifying selected Lambda members, not blindly traversing arbitrary dependency trees. Reject unsupported layouts with actionable errors.
- Generate ignore entries for exact known derived paths without hiding handwritten .rs. Treat .lambda/ and target/ as derived metadata. Document what happens if state disappears while derivative files remain; explicit safe recovery must not overwrite unverified files.
- `lambda new` calls Cargo new (respect library/binary, name, edition and supported flags); replace only the Cargo-created starter .rs in a newly created, verified directory. For `lambda init`, never delete an existing Rust file. Support a deliberate non-destructive mixed project initialization; do not assume permission to convert conventional Rust.
- `lambda emit` materializes ordinary .rs files without compiling; support one-file emit with explicit output and project emit with an explicit external destination. Portable export must preserve supported Cargo layout, manifest, lockfile, native files, relevant assets and relative path dependency semantics. Reject exports that cannot preserve them; do not claim arbitrary workspace portability unless tested. Exclude secrets, build caches and local state from external exports; avoid accidental copying beyond project scope. Never overwrite a non-empty destination without an explicit safe policy.

## 6. Blaze by default

Official integration references:
- https://ix.dev/blaze/
- https://ix.dev/blaze/install
- https://ix.dev/blaze/start

Blaze is an external compiler/build engine with its own toolchain, not a Rust dependency of Lambda. It reads Cargo.toml. Its incremental and affected-test capabilities are especially useful for agent iteration. Don't invent Blaze configuration or invoke undocumented switches. Verify installed version, supported OS/architecture, command behavior, installation and licensing against official documentation and actual runs. Windows support is described as experimental; some releases do not ship every architecture.

Every new project must have an explicit default backend selection. Proposed Lambda-owned configuration (not a Blaze file):
```toml
[build]
backend = "blaze"
fallback = "cargo"
release_backend = "cargo"
```

- Project setup detects Blaze on PATH, probes a supported version and verifies a starter project with the actual tool. If missing, use safe explicit provisioning: offer/execute a documented `lambda setup` or `lambda new --install-blaze` only with consent; support `--no-install` and noninteractive mode. No unannounced network installs, sudo, persistent daemons beyond Blaze's normal behavior, global PATH changes or remote shell execution. Ordinary `lambda new` still writes Blaze preference and supplies precise install instructions so no project setup is needed on a machine with Blaze already installed.
- The Lambda installer may offer explicit opt-in Blaze installation and verify it afterward; no bundled Blaze binaries without verified redistribution permission.
- `lambda build/run/check/test` first generates Rust then invokes Blaze for development when available and supported. For canonical release builds use Cargo/rustc. Forward supported arguments and stdout/stderr/stdin, preserve working directory, environment and exit status. `--` separates program/test arguments. Support explicit backend selection `--backend cargo|blaze`. Do not pass Lambda-only flags downstream.
- Cargo remains responsible for new/init/add/remove/update and dependency locking. Do not implement package resolution. Use Cargo's native format/tools for emitted Rust.
- Fallback only on confirmed unavailable/unsupported backend or a clearly documented unsupported command/configuration detected before execution, with visible explanation. Never hide a compiler/test failure by retrying with Cargo and pretending Blaze passed. Explicit Blaze selection fails clearly if unavailable; explicit Cargo works independently.
- Establish an actual integration test using a fresh Lambda project and real Blaze (build, run, check and test), followed by a one-function edit, regenerating only the changed file and checking the new output. Run complete test selection during gates; cached selective tests are optional during iteration. Record unsupported platforms explicitly. Do not assert speedups without measurements.
- The emitted Rust and all starter dependencies must also build with ordinary stable Cargo/rustc. No Blaze-specific syntax, special std, effects, custom compiler features or mandatory daemon coupling.
- If Blaze is unavailable on the execution host, validate Cargo mode and unit-test backend selection, but mark real Blaze verification blocked; do not mark the Blaze acceptance criterion complete. Provide the user with the exact remaining validation command.

## 7. CLI contract

```text
lambda new <path> [--lib|--bin] [--backend cargo|blaze] [--install-blaze]
lambda init [path]
lambda setup [--blaze]
lambda doctor
lambda emit [file] [--out <path>]
lambda build [cargo/blaze flags]
lambda run [flags] [-- application args]
lambda check [flags]
lambda test [flags] [-- test args]
lambda add <crate> [cargo flags]
lambda remove <crate> [cargo flags]
lambda update [cargo flags]
lambda fmt [--check]
lambda clean
lambda --help
lambda --version
```
Define backend flag placement in help and tests. Implement argument forwarding for tested subsets and explicit rejection of unsupported flags. A regular Cargo project with no .lm files may be built without mutation. `doctor` reports tool versions, selected backend, supported modes, and actionable missing prerequisites without installing anything. `fmt` initially checks/normalizes only explicitly supported Lambda formatting rules (or delegates generated Rust formatting in an export); never run rustfmt over .lm or reverse-transpile formatted Rust. If Lambda formatting is not implemented, omit the command or make its limited generated-Rust mode explicit; no misleading no-op. `clean` maintains ownership protections and forwards supported Cargo cleanup.

## 8. Version-by-version deliverables

### v0.1.0 — Deterministic lexical foundation
Implement the repository, Rust CLI/library, error types, UTF-8 byte spans and protected lexical states for the specified stable Rust syntax. Build a minimal single-file `emit` and an embryonic colon-block example; make standard Rust the oracle. Establish test fixtures, temporary directories, subprocess test utilities, and CI baseline. Test strings, raw strings, nested comments, macro delimiters, lifetimes, malformed input, line endings, unicode, EOF, no-panic behavior, and native source preservation. Deliver an executable that emits a working hello-world Rust program.
**Gate:** all lexer tests; fixture emission compiled and executed by real rustc; exact expected stdout; malformed input produces nonzero status and source location; clean canonical build.

### v0.2.0 — Indentation and block transformation
Implement contextual colon parsing and the indentation stack. Support functions, structs, enums, modules, traits, impls, control flow, nested blocks and match expressions, continuation lines and native braces. Write positive/negative golden tests and compile-pass fixtures for every documented context. Include mixed nesting, multiline signatures, else alignment, comment-only lines, labels, generic bounds, path separators, block-expression punctuation, empty and malformed blocks. Document native escape hatches.
**Gate:** all v0.1 tests plus golden, compile-pass/fail and actual execution tests for the supported grammar. No known incorrect lowering. Unsupported cases are documented and fail rather than silently alter meaning.

### v0.3.0 — Haskell comments and Rust coexistence
Implement line comments, nested multiline comments and specified doc comment mapping if included. Test protected content, Rust comments inside/outside Lambda comments, adversarial delimiter sequences, line mappings, adjacent minus, Unicode, comments before/after headers and dedents, macro interiors, and mixed native Rust. Add negative tests for unterminated comments.
**Gate:** all earlier tests, byte/semantic preservation of protected content, compiled examples including comment-adversarial cases; docs generated successfully for supported documentation comments.

### v0.4.0 — Semantic reliability
Broaden tested support for generics, where clauses, lifetimes, async, traits, pattern matching, iterator chains, closures, error propagation, conditional compilation and attributes. Add representative native macro and derive fixtures; preserve arbitrary macro token trees. Expand only safe syntax forms, retaining braces for ambiguity. Use property tests/fuzz inputs for determinism, bounded resource use, no panics, valid output and source-span consistency. Add paired Rust/Lambda programs with observable drop order, return values, control flow, ownership, mutation, and output; compare compilation and execution, including compile-fail borrow/type cases.
**Gate:** paired semantic tests, real compiler tests, all previous fixtures, fuzz/property corpus without known crashing inputs; documented grammar/compatibility matrix.

### v0.5.0 — Projects, Cargo and Blaze
Implement safe generation ownership and project discovery; new/init, emit, build/run/check/test, basic Cargo dependency forwarding, doctor, backend config and selection. Default generated projects select Blaze; set up starter code and smoke tests. Validate a real external Rust crate, derive macros, mixed .rs/.lm modules, bin/lib targets, relative assets and local path dependencies. Verify repeat build, unchanged timestamps, edited generated outputs, collision refusal and stale source handling. Implement actual Blaze integration and explicit Cargo selection.
**Gate:** create a project from an empty temp directory using the real CLI; build, run, check and test through Blaze on a supported installed host; repeat through Cargo, compare expected behavior; add a dependency and test it; edit and rebuild; explicit fallback tests; no destructive writes. If external installation/network is blocked, record exactly which tests remain unverified and do not advance past the gate.

### v0.6.0 — Diagnostics and fidelity
Implement generated-to-source mapping and structured Cargo diagnostics (and Blaze diagnostics where supported by verified CLI). Show accurate .lm locations, original messages and generated paths for unmappable ranges; avoid false remapping of macros or native code. Improve handling of Cargo workspaces, custom targets, build scripts, include!/include_str!, test/example targets, Cargo configuration, nested modules and paths with spaces. Implement robust CLI flags and output behavior, safely recover interrupted/concurrent generation. Add portable export, documented formatting behavior and cleanup. Keep advanced unsupported layouts explicit.
**Gate:** compile and run a representative suite of supported project layouts with native dependencies and assets; deliberately trigger errors and verify remapping, exit status and no damage; export standalone supported projects and compile from fresh directories without Lambda.

### v0.7.0 — Distribution and cross-platform installation
Implement scripts, release archives, checksums and CI matrix; installation/uninstallation and update recovery. Test local host installation in a temporary prefix, PATH behavior, upgrades, failure rollback and uninstall. Test windows PowerShell and Unix shell installers on their actual platforms via CI or available runners. Ensure native path handling, CRLF, case folding, permissions and subprocess behavior. Test macOS Apple Silicon/Intel, Linux x86_64/ARM64, Windows x86_64 as available; only advertise actually validated targets. Blaze support varies by release; use the documented Cargo mode when unsupported. Ensure the Lambda binary installed from a release archive works without a Lambda source checkout.
**Gate:** verified install/build/run/test/emit/uninstall smoke flows on supported platforms; release archives match advertised binaries and checksums. CI definitions are not proof of CI success. Record untested target status; do not advertise unverified platforms as certified.

### v0.8.0 — Hardening, security and performance
Review every destructive path, traversal, symlink/reparse handling, manifest collision, corrupted state, concurrent invocation, command injection, invalid UTF-8, resource exhaustion, installer integrity and environment behavior. Add seeded/property/negative tests. Audit dependencies and license inventory; record upstream advisories and remediation. Benchmark emission and actual cold/warm builds on a fixed fixture, report hardware, versions and methodology; avoid unsupported performance claims. Verify incremental generation actually leaves unchanged files alone. Run full regression and clean release tests.
**Gate:** no unresolved critical/high defects within the claimed supported scope, no unchecked destructive operations, no known silent miscompilation, reproducible full suite, documented limitations and measured performance results.

### v0.9.0 — Final pre-1.0 release candidate
Freeze features. Create clean-install end-to-end validation matrix, verify documentation commands from a fresh checkout, exercise actual user workflows without editing hidden internal files. Obtain build/test evidence for supported platforms, full Cargo and Blaze parity for claimed supported development cases, installer verification, release packaging, and standalone emitted Rust projects. Audit the repository for secrets, absolute machine-specific paths, build outputs, temporary data and unpublished credentials. Review docs against implementation and every command against help. Have the final clean release executable report v0.9.0.
**Gate:** all accumulated tests pass with no hidden failures, all claimed target/backend combinations have real evidence, documented scope and known limitations, complete installation and source-build instructions, release archives/checksums ready and final verification report. Report blockers honestly if network, time, toolchains or remote CI limit verification. Distinguish local-ready, cross-platform-verified and publish-ready. v1.0.0 is reserved for the user's subsequent authorization; do not advance automatically.

## 9. Installation, releases and GitHub readiness

The user wants to upload the entire repository to GitHub. Do not actually publish it. Include:
- README with mission, exact syntax reference and examples, prerequisites, supported platform/backend matrix, real quickstart, troubleshooting, source build, installation and uninstall.
- Architecture rationale, grammar/ambiguity rules, CLI/project config, compatibility limits, security policy, contribution workflow, changelog and per-release evidence. No fictional CI badges, download links or claims. If owner is unknown, use an explicit placeholder in docs and workflow inputs; resolve or derive repository identity before generating public commands. Ask user to choose a software license before declaring open-source licensing or redistribution; preserve any existing license.
- User-level install by default where platform appropriate; macOS supports explicit `/usr/local/bin/lambda` install (or user-writable `$HOME/.local/bin/lambda`), Linux `$HOME/.local/bin` or explicit `/usr/local/bin`, Windows a documented per-user executable directory/PATH method. Respect existing binaries; avoid altering PATH/profile automatically without opt-in. System-wide install may require user-approved elevation only for the final local file placement, never for network downloads, builds or execution of remote scripts. Don't install globally on the user's host without authorization; test a staged prefix first.
- Source installation: `cargo build --release --locked` and `cargo install --path . --locked` from a verified checkout. Document normal Rust toolchain installation separately and any supported Blaze version.
- Release archives per verified target, SHA256SUMS, optional trusted signing/attestations, pinned release versions, release manifest and reproducible packaging commands. Sign/attest only through authorized identity and actual CI; never invent signatures. Pin trusted CI actions to reviewed commit SHAs, minimize workflow permissions, do not publish from PR code, do not embed secrets. Release workflows should only publish on explicit authorized release tagging/dispatch; configure CI on push/PR.
- Secure download instructions: use HTTPS-only curl with TLS verification, no insecure flags, follow only HTTPS redirects, pin version, save to a temporary file, inspect and verify against an independently trusted signature/checksum, then execute locally if appropriate. Never recommend `curl | sh`, `irm | iex`, or download-and-execute without verification. Hashes from the same compromised channel alone do not prove provenance. If trusted signing isn't yet available, describe that limitation and prefer source builds until release authenticity can be established. Do not pretend unpublished URLs exist.
- Template (fill only with real verified release metadata):
```sh
curl --fail --show-error --silent --location \
  --proto '=https' --proto-redir '=https' --tlsv1.2 \
  --output lambda-release.tar.gz '<verified HTTPS versioned asset URL>'
# Verify a trusted expected SHA-256 or signature before extracting or installing.
# Use a staging directory; reject archive traversal, unexpected files and symlinks.
```
- Installer must detect target, verify archive identity/checksum before extraction, validate archive entries, place only intended binary atomically, support explicit prefix and uninstall/rollback, never overwrite unknown executable without consent. Document Windows equivalent with verified download and Get-FileHash or validated signature. Blaze setup uses its official pinned/verified artifacts and equivalent safeguards; do not blindly pipe upstream installers.
- Local developer installation is not synonymous with public distribution. Do not block development on an unknown GitHub URL, signing identity or license; do block public-release-ready claims until relevant decisions and verification are complete.

## 10. Required final report

At the end of the session deliver:
1. Canonical repository path and final verified version; list local commits/tags, if created.
2. Version table (0.1 through 0.9) with status and exact real evidence files.
3. Installation commands proven on the host and one new-project quickstart.
4. Number and results of tests/checks, verified platforms, verified Blaze version and behavior, canonical Rust version, unresolved issues and exact repro commands.
5. Locations of release archives, SHA256SUMS, documentation, CI workflows and supported scope.
6. Outstanding user decisions (GitHub owner, license, signing, public publishing, system installation etc.) as applicable.
7. Explicit state: production-ready within the verified scope, or not yet ready and why. Never imply absolute correctness or untested portability.

## 11. Start now

Implement the complete progression, not an overengineered compiler. Preserve Rust. Make Lambda pleasant to read and write. Prioritize a verified usable local product and advance toward a release candidate only through evidence. Do not claim success for future CI, future uploads or unfinished work.
