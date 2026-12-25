# {{title}}

An app for iOS and Android, made with [RustUI](https://github.com/ChillCrabLtd/rust-ui).

```sh
cargo rustui run --hot  # in a window that shows changes when you save them
cargo rustui ios --hot  # the same in an iOS simulator
cargo rustui android    # on a connected device or emulator
cargo rustui preview    # draws the functions with #[preview] into PNG files
cargo test
```

- `src/lib.rs`: the app
- `tests/app.rs`: its tests
- `resources/`: colours, translations, images and the icon
