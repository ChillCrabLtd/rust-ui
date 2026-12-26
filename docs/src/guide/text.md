# Text and input

## Text

<!-- view: #[state(3)] count: i32, #[state(1234.5)] price: f64 -->
```rust
Text("{self.count} messages").font(.headline)
Text("With **Markdown** and [a link](https://example.com)")
Text(self.price.get(), format: .currency(code: "EUR"))
Text(Date(2026, 3, 18).at(14, 5), format: .dateTime(date: .long, time: .shortened))
Text("One ") + Text("sentence").bold().foregroundStyle(.orange)
Text("Tap {Image(systemName: \"plus\")} to add one")
```

- `.font(.body)` and the other text styles grow with the text size that the user has set. `.font(.system(size: 17))` does as well.
- `.lineLimit(2)`, `.multilineTextAlignment(.center)`, `.minimumScaleFactor(0.5)` and `.truncationMode(.middle)` decide what happens when there is little room.
- A `&str` is translated if there is a translation. A `String` never is, since it may be something that the user wrote. In a function, write `LocalizedStringResource("..")` for text to translate.
- `.textSelection(.enabled)` lets people copy it. `AttributedString` styles parts of a text that you do not know beforehand.

## Fields

```rust
use rustui::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    Name,
    Age,
}

#[view]
pub struct SignUp {
    #[state]
    name: String,
    #[state]
    age: Option<i32>,
    #[state]
    about: String,
    #[focus_state]
    focus: Option<Field>,
}
impl View for SignUp {
    fn body(self) -> impl View {
        ui! {
            Form {
                TextField("Name", text: $name)
                    .focused($focus, equals: Field::Name)
                    .textContentType(.name)
                    .textInputAutocapitalization(.words)
                    .submitLabel(.next)
                    .onSubmit { self.focus = Some(Field::Age) }
                TextField("Age", value: $age, format: .number)
                    .focused($focus, equals: Field::Age)
                    .keyboardType(.numberPad)
                TextField("About you", text: $about, axis: .vertical).lineLimit(1..=4)
                Button("Done") { self.focus = None }
            }
            .scrollDismissesKeyboard(.interactively)
            .onAppear { self.focus = Some(Field::Name) }
        }
    }
}
```

- `#[focus_state]` says which field has the keyboard. Setting it moves the keyboard, and `None` puts it away.
- `value:` with `format:` reads numbers, prices and dates in the way the user's language writes them. An `Option` is `None` while the field is empty.
- `axis: .vertical` lets a field grow with its text. `TextEditor` is for long text, and `SecureField` for passwords.
- `ToolbarItem(placement: .keyboard) { .. }` puts buttons above the keyboard.

What is typed goes through the system's keyboard on iOS, with its suggestions and with input methods for Vietnamese, Chinese, Japanese and Korean. On Android that is still missing.

## Choosing

<!-- view: #[state(1)] size: i32, #[state(Date(2026, 3, 18))] day: Date, #[state(Color::ORANGE)] color: Color -->
```rust
Picker("Size", selection: $size) {
    Text("Small").tag(1)
    Text("Large").tag(2)
}
.pickerStyle(.segmented)
DatePicker("Day", selection: $day, displayedComponents: [.date])
ColorPicker("Colour", selection: $color)
Stepper("{self.size} pieces", value: $size, in: 1..=9)
```

A `Date` is a day and a time as a clock on the wall shows it, without a time zone. `Date::now()` and `Date::from(system_time)` give the local time.

## For everyone

VoiceOver reads the text of your views. Say more where that is not enough: `.accessibilityLabel("Delete")`, `.accessibilityValue(..)`, `.accessibilityHint(..)`, and `.accessibilityElement(children: .combine)` to read a group at once. Tests find views by the same labels, and `app.host.accessibility_audit()` in a test finds missing labels, weak contrast and buttons that are too small.
