Local development on macOS arm64. Network DNS unavailable for rustup. Stable installed as 1.100.1, enforced by scripts/check. Case-insensitive filesystem. See verification logs.
- 0.1.0 — lexer
- 0.2.0 — layout
- 0.3.0 — comments
- 0.4.0 — semantics

- 0.5.0 — Cargo-only projects
- 0.6.0 — Diagnostics, workspace generation, recovery and standalone export
- 0.7.0 — Local macOS packaging and staged installer
- 0.8.0 — Generation safeguards, regression corpus and performance measurements

The Cargo-only directive supersedes the original backend requirements. No global tools were removed. Local verification covers Apple Silicon macOS. Other CI targets, a complete advisory scan, release signing, licensing and publication remain outstanding. Earlier commits contain local paths in build logs. Review history before public distribution.
- 0.9.0 — Cargo-only local release candidate for Apple Silicon macOS
- 0.9.1 — Syntax normalization and Cargo interoperability verified locally. See [verification](verification/v0.9.1.md) and [grammar](language.md).
- 0.9.2 — Corrected hybrid block parsing, headers, initializers and numeric continuations. [Verification](verification/v0.9.2.md) covers the compiler and an unmodified Desktop Workspace rebuild.
- 0.9.2.1 — Hidden Rust generation and migration. [Verification](verification/v0.9.2.1.md) covers installed project creation, Cargo integration and a temporary Workspace rebuild.
