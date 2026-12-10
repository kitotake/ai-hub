name: CI

on:
  push:
    branches: [main]
    paths-ignore: ["mobile/**"]
  pull_request:
    paths-ignore: ["mobile/**"]

permissions:
  contents: read

concurrency:
  group: ci-${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: true

jobs:
  web:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
      - run: npm ci
      - run: npm run verify # contrat + lock + identité + fournisseurs + typecheck + lint + tests
      - run: npm run build
      - run: npx playwright install --with-deps chromium
      - run: npm run test:ui

  logic:
    # Logique pure sans Tauri : tests rapides, pas de 0xc0000139 (audit E4).
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy, rustfmt
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: crates/ai-hub-logic
      - run: cargo fmt --manifest-path crates/ai-hub-logic/Cargo.toml --check
      - run: cargo clippy --manifest-path crates/ai-hub-logic/Cargo.toml --all-targets --locked -- -D warnings
      - run: cargo test --manifest-path crates/ai-hub-logic/Cargo.toml --locked

  tauri-windows:
    runs-on: windows-latest
    needs: [web]
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
      - run: npm ci
      - run: npm run build # generate_context! embarque ../dist
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy, rustfmt
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: src-tauri
      - run: cargo fmt --manifest-path src-tauri/Cargo.toml --check
      - run: cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
      - run: cargo test --manifest-path src-tauri/Cargo.toml --locked # récupération au démarrage
      - run: cargo check --manifest-path src-tauri/Cargo.toml --locked
