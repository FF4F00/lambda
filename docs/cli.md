Run from a package root. Use lambda new PATH [--lib|--bin] or lambda init [PATH]. Build, run, check and test invoke Cargo. Use -- before application arguments. Run lambda doctor for versions.

Use lambda emit to regenerate project files or lambda emit FILE.lm [--out FILE.rs] for stdout or a new file. Add, remove, update and clean delegate to Cargo. Clean leaves generated files in place. Use native rustfmt on exported Rust only. Custom targets must use the scanned directories. Do not use flags that switch manifests or project roots.

Only src, tests, benches and examples are scanned. Use ASCII filenames with letters, digits, spaces, underscores, periods and hyphens. Keep native dependencies outside these directories. Generated Rust stays under .lambda/rust/. Lambda maintains Cargo.toml target paths automatically. Use lambda emit after checkout and before invoking Cargo directly. Do not commit .lambda or target.

If a generated file has changed or the registry disappeared, preserve a backup and compare both sources. Move the conflicting .rs outside the project after reviewing any edits, then repeat emit. Never remove handwritten Rust to clear a collision.

Workspace roots support explicit relative members marked by Lambda.toml. Generate all marked members before Cargo package selection. Build and check supplement Cargo diagnostics for direct spans in unchanged generated files. Explicit message formats, run and test preserve Cargo output.

Use lambda emit --out NEW_DIR for standalone projects with Cargo.lock. Export includes Cargo.toml, Cargo.lock, build.rs and nonhidden .rs and .txt files in scanned roots. Review those files for sensitive contents. Other assets and custom layout exports are unsupported. Path dependencies, workspace manifests and local .cargo configuration are refused.
