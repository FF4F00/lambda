# Source installation smoke test for Windows CI
$ErrorActionPreference = 'Stop'
$prefix = Join-Path $env:TEMP ([guid]::NewGuid())
cargo install --locked --path . --root $prefix
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& "$prefix/bin/lambda.exe" --version
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo uninstall --root $prefix lambda
exit $LASTEXITCODE
