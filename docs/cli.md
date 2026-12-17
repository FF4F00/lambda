Run from a package root. Use lambda new PATH [--lib|--bin] or lambda init [PATH]. Build, run, check and test invoke Cargo. Use -- before application arguments. Run lambda doctor for versions.

Use lambda emit to regenerate project files or lambda emit FILE.lm [--out FILE.rs] for stdout or a new file. Add, remove, update and clean delegate to Cargo. Clean leaves generated files in place. Format, export, custom targets, workspace selection and remapped diagnostics are pending. Do not use flags that switch manifests or project roots.

Only src, tests, benches and examples are scanned. Use ASCII filenames with letters, digits, spaces, underscores, periods and hyphens. Keep native dependencies outside these directories. Add exact new generated paths to .gitignore when extending a starter. Do not commit .lambda or target.

If a generated file has changed or the registry disappeared, preserve a backup and compare both sources. Move the conflicting .rs outside the project after reviewing any edits, then repeat emit. Never remove handwritten Rust to clear a collision.
