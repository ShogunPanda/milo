# Milo development guide

## Parser internals

Milo leverages Rust's [procedural macros](https://doc.rust-lang.org/reference/procedural-macros.html), [syn](https://crates.io/crates/syn), and [quote](https://crates.io/crates/quote) crates to define actions and matchers for the parser.

See the [macros](./macros/README.md) internal crate for more information.

## Build WebAssembly and C++ locally

Required tools:

- [cargo-make](https://github.com/sagiegurari/cargo-make).
- Rust 1.91.1, installed via [rustup](https://rustup.rs/).
- [rust-cbindgen](https://github.com/mozilla/cbindgen).
- [Binaryen](https://github.com/WebAssembly/binaryen), providing `wasm-opt`.

Install the stable toolchain and the WebAssembly target. Only C++ header generation needs nightly during the build, to expand macros for cbindgen.

```sh
rustup toolchain install 1.91.1 --component clippy --target wasm32-unknown-unknown
rustup toolchain install nightly-2026-12-11 --profile minimal
```

Run from the repository root:

```sh
makers
```

This produces debug and release builds for each language in the top-level `dist` folder.

Build tooling is compiled from `scripts` into standalone Rust binaries. Node.js and npm dependencies are not required to build the parser or generate its C++ and WebAssembly packages.

Both WebAssembly builds use `panic = "abort"`. The debug build also enables the `on_state_change` callback and provides more detailed WebAssembly errors.

The parser uses `no_std` with `alloc`. Rust applications supply the allocator and panic handler. The standalone builds use Talc for single-threaded WebAssembly and the system allocator for native Unix libraries. For WebAssembly alone, run `sh scripts/wasm/build.sh` from the repository root. This is the same script used by `makers wasm` and the npm release workflow.

Rust formatting, fuzzing and Miri use nightly. Run `rustup toolchain install nightly-2026-12-11 --component rustfmt` for `makers format:rust`. See [the fuzzing guide](./parser/fuzz/README.md) for fuzzing and Miri.

For JavaScript linting and formatting, install the development dependencies with `pnpm install`.

## Run tests

Run `makers test` from the repository root for the Rust and WebAssembly suites, or `makers test:wasm` to build and test only WebAssembly.

The WebAssembly suite uses Node.js's built-in test runner and tests the release SIMD package by default. Set `MILO_VARIANT=no-simd` to select the non-SIMD package instead. After building, run `pnpm test:wasm` to rerun it without rebuilding.

Tests live in `parser/wasm/test` and mirror the Rust integration tests in `parser/tests` with the same case names: basic, benchmark, compliance, issue, undici, and upgrade. Issue regressions use the `issue_<number>__<description>` naming convention. The llhttp suite is not yet ported.

## Build WebAssembly with Docker

Run the official Node.js wasm-builder image directly from the repository root. Mount the sources read-only and choose a writable host directory for the generated artifacts:

```sh
mkdir -p /path/to/milo-wasm-output
docker run --rm \
  -v "$PWD:/src:ro" \
  -v "/path/to/milo-wasm-output:/output" \
  ghcr.io/nodejs/wasm-builder@sha256:5ecea9516595a114abd0f1b8f5458b293f116fe40906249b61b5f2be040bc203 \
  sh /src/scripts/wasm/build.sh docker
```

The v0.0.11 image provides Alpine Rust 1.91.1, the WebAssembly target and Binaryen 128. Only the locked Cargo dependencies need downloading. The output directory receives both `debug` and `release` packages.

## Contributing

- Check the latest default branch to make sure the feature hasn't been implemented or the bug hasn't been fixed yet.
- Check the issue tracker for existing requests and contributions.
- The contribution workflow uses a fork and a feature or bugfix branch, followed by commits and a push when the contribution is ready.
- Add tests for changes to prevent regressions.
