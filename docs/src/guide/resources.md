# Resources and languages

Put a `resources` folder next to `Cargo.toml`, with plain files in it:

```text
resources/
  colors.toml            brand = { light = "#B04A00", dark = "#FF8A5B" }
  images/                photo.png  photo@2x.png  photo.dark.png  map.svg
  icons/                 crab.svg
  fonts/                 Pacifico-Regular.ttf
  strings/en.toml
  strings/vi.toml
  icon.png               the icon of the app, 1024 × 1024 pixels
```

`rustui::resources!();` in `lib.rs` gives all of it names that the compiler checks:

<!-- view: -->
```rust
Image(.photo).resizable().scaledToFit()
Label("Crab", image: .crab).foregroundStyle(.brand)
Text("Large").font(.custom("Pacifico", size: 28))
```

In other files, write `use crate::app_resources::*;` to have the names there as well.

- Pictures can be PNG, JPEG, WebP, GIF and SVG. `@2x` and `@3x` are for sharper screens, `.dark` for dark mode.
- An icon is an SVG file of one colour. It takes the size, the weight and the colour of the text around it.
- There are over 100 icons that need no file, with the names of SF Symbols: `Image(systemName: "star.fill")`. `ICON_NAMES` lists them. They are drawn for RustUI, as Apple's are only for its own platforms.

## Languages

There is one file for each language. A text in the code is the key of its translation:

```toml
# resources/strings/vi.toml
"Delete" = "Xóa"
"{count} guests" = "{count} khách"
greeting = "Xin chào {name}!"
```

```toml
# resources/strings/en.toml
"{count} guests" = { one = "{count} guest", other = "{count} guests" }
greeting = "Hello, {name}!"
```

<!-- view: #[state(2)] guests: i32, #[state("Ada")] name: String -->
```rust
Text("{self.guests} guests")
Text(.greeting(self.name.get()))
```

- Values go by their place, so the names between braces need not be those in the code.
- `one`, `few`, `many` and `other` are the plural forms that the language needs.
- Numbers, dates and money are written as the language does. RustUI has its own words, such as "Cancel" and "Search", in 32 languages.
- `.environment(Locale("vi"))` sets the language of a view, and `cargo rustui snapshot --language en,vi` draws the app in several.
- Arabic and Hebrew start at the right, and layouts turn around by themselves. That is why there are `leading` and `trailing`, and not left and right.
