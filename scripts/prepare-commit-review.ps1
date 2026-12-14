# Lance en local les mêmes contrôles que la CI. À exécuter avant chaque commit.
# Première fois pour les tests UI : npx playwright install chromium
$ErrorActionPreference = 'Stop'

function Step([string]$Name, [scriptblock]$Command) {
    Write-Host "==> $Name" -ForegroundColor Cyan
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "Échec : $Name" }
}

Step 'cargo fmt (logic)'     { cargo fmt --manifest-path crates/ai-hub-logic/Cargo.toml }
Step 'cargo fmt (src-tauri)' { cargo fmt --manifest-path src-tauri/Cargo.toml }
Step 'clippy (logic)'        { cargo clippy --manifest-path crates/ai-hub-logic/Cargo.toml --all-targets --locked -- -D warnings }
Step 'tests Rust (logic)'    { cargo test --manifest-path crates/ai-hub-logic/Cargo.toml --locked }
Step 'clippy (src-tauri)'    { cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings }
Step 'npm run lint'          { npm run lint }
Step 'npm run verify'        { npm run verify }
Step 'npm run build'         { npm run build }
Step 'tests UI'              { npm run test:ui }

Write-Host 'Tout est vert.' -ForegroundColor Green
