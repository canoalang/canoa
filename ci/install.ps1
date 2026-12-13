$ErrorActionPreference = 'Stop'
rustup toolchain install 1.98 stable --profile minimal
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if ((node --version) -ne 'v26.14.0') { throw 'Node 26.14.0 required' }
if ((bun --version) -notmatch '^1\.4\.') { throw 'Bun 1.4 required' }
npm ci --prefix tests/conformance --ignore-scripts
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
