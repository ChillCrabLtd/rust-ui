# Working on RustUI

```sh
cargo test --workspace                          # everything, without a window
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo run -p showcase                           # all components, in a window
cargo rustui ios --package showcase             # in a simulator
```

- The behaviour to match is that of SwiftUI on the newest iOS. When in doubt, write a small SwiftUI app, measure it, and note the numbers in [Measurements of iOS 27](ios-27-metrics.md).
- A new view or modifier needs a test, an entry in `crates/rustui-macros/src/check.rs` if it has labels, a use in `crates/rustui/tests/labels.rs`, and a line in [SwiftUI and RustUI](swiftui.md) and the [changelog](changelog.md).
- The type that a modifier returns names the view only once: two of them double it, and ten make a thousand. A closure names all the types of the function that it is in, so keep closures in an `Rc`. `crates/rustui/tests/types.rs` tries every modifier.
- `cargo test` compiles the code in `docs/src/guide`, and checks the names in `docs/src/swiftui.md`. After a change to how components look: `cargo run -p guide-check --example pictures`.
- Every `unsafe` block says why it is sound, which clippy checks. What only exists on iOS is checked with `--target aarch64-apple-ios-sim`.
- Everything in the repository is in plain English: code, comments, documentation, samples and commit messages. Only the words that the framework itself has in other languages are not.
- Comments are documentation: `///` for functions, types, fields and constants, `//!` for files. No comments inside of functions that tell what the code does or how it came about, and no notes. The one exception is `// SAFETY:` at `unsafe` blocks, which clippy asks for.
- All documentation is this website. Its pages are in `docs/src`, and a new one gets a line in `docs/src/SUMMARY.md`. `mdbook serve docs --open` shows them while you write (`cargo install mdbook`). A push to `main` that changes them publishes the site.
- No server runs the tests: the first three commands above have to pass before a push.

Longer tests, before a release:

```sh
RUSTUI_FUZZ=100000 cargo test --release -p rustui --test fuzz
RUSTUI_FUZZ=1000000 cargo test --release -p rustui-macros
RUSTUI_FUZZ=5000 cargo test --release -p showcase --test random
RUSTUI_ROUNDS=20000 cargo test --release -p rustui --test memory
```

## Versions

All crates have the same version, and are released together.

- **Before 1.0**, a new minor version (0.2, 0.3) can change the API, and a patch version (0.2.1) does not. The changelog says what to do about each change.
- **From 1.0 on**, [semantic versioning](https://semver.org): what compiles goes on compiling until the next major version. How things look follows iOS, and can change in minor versions.
- What is marked `#[doc(hidden)]`, and the modules `host`, `platform`, `render`, `scene` and `shell` that connect RustUI to a system, can change at any time.

**Rust:** the oldest version that works is `rust-version` in `Cargo.toml`. It is never newer than the stable version of 12 weeks before, goes up only when RustUI or one of its dependencies needs that, and never in a patch version. Clippy finds uses of newer functions of the standard library. Before a release:

```sh
rustup toolchain install 1.96 --profile minimal
cargo +1.96 check --workspace --all-targets
```

## Publishing

`cargo package --workspace` builds every crate from what would be uploaded, in the right order. **Not possible yet:** the name `rustui` belongs to another project on crates.io, and so do `rust-ui` and `rust_ui`, so the main crate needs another name there. The library can still be called `rustui`:

```toml
[package]
name = "the-new-name"

[lib]
name = "rustui"
```

Apps then write `rustui = { package = "the-new-name", version = "0.1" }`, and nothing else changes. The other crates' names are free.
