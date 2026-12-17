# Local installation

Use a trusted source checkout with Rust 1.100.1 and Cargo. See README for a temporary prefix or use cargo install --path . --locked for your Cargo bin directory. Remove with cargo uninstall lambda.

On Apple Silicon macOS, scripts/package creates a single executable archive in dist/vVERSION with SHA256SUMS and manifest.txt. Run scripts/install "$HOME/.local" ARCHIVE TRUSTED_SHA256. Use the full archive path and a separately authenticated digest. The script checks architecture, digest, entry type, name and executable version before replacement. It records the binary digest in bin/.lambda.sha256. Reuse the command to upgrade or reinstall a previous trusted archive. Remove with scripts/install "$HOME/.local" --uninstall. No PATH or profile changes are made. Use a private writable prefix. Do not run simultaneous installers.

These are unsigned local artifacts. A checksum beside a download cannot establish authenticity. No remote distribution is configured. Windows and Linux remain unverified. For Windows source installations, see scripts/windows.ps1. For any future Windows archive compare Get-FileHash -Algorithm SHA256 with a trusted digest before use.
