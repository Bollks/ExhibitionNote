$ErrorActionPreference = "Stop"
$env:RUSTUP_HOME = "D:\DevTools\Rustup"
$env:CARGO_HOME = "D:\DevTools\Cargo"
$env:Path = "$env:CARGO_HOME\bin;$env:Path"

function Invoke-VerificationStep {
  param([scriptblock]$Command)

  & $Command
  if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
  }
}

Invoke-VerificationStep { pnpm format:check }
Invoke-VerificationStep { pnpm lint }
Invoke-VerificationStep { pnpm typecheck }
Invoke-VerificationStep { pnpm check:confirmation-boundary }
Invoke-VerificationStep { pnpm test:run }
Invoke-VerificationStep { pnpm build }
Invoke-VerificationStep { cargo fmt --manifest-path src-tauri/Cargo.toml --all --check }
Invoke-VerificationStep { cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings }
Invoke-VerificationStep { cargo test --manifest-path src-tauri/Cargo.toml }
Invoke-VerificationStep { cargo check --manifest-path src-tauri/Cargo.toml }
