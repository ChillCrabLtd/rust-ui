//! Typing: fields, the keyboard they ask for, moving between them, and long text.

use rustui::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Name,
    Email,
    Password,
}

#[view]
pub struct WritingScreen {
    #[state]
    name: String,
    #[state]
    email: String,
    #[state]
    password: String,
    #[state(false)]
    signed_up: bool,
    #[state]
    code: String,
    #[state]
    message: String,
    #[state]
    sent: Vec<String>,
    #[state("The quick brown fox jumps over the lazy dog.\nTiếng Việt, 日本語, 한국어, 👨‍👩‍👧‍👦 🇻🇳")]
    notes: String,
    /// Which field of the form has the keyboard.
    #[focus_state]
    field: Option<Field>,
    #[focus_state]
    writing: bool,
}

impl View for WritingScreen {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("Sign up", footer: "Next moves to the field below, and the last one submits.") {
                    TextField("Full name", text: $name)
                        .focused($field, equals: Field::Name)
                        .textContentType(.name)
                        .textInputAutocapitalization(.words)
                        .submitLabel(.next)
                        .onSubmit { self.field = Some(Field::Email) }
                    TextField("Email address", text: $email)
                        .focused($field, equals: Field::Email)
                        .keyboardType(.emailAddress)
                        .textContentType(.emailAddress)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .submitLabel(.next)
                        .onSubmit { self.field = Some(Field::Password) }
                    SecureField("New password", text: $password)
                        .focused($field, equals: Field::Password)
                        .textContentType(.newPassword)
                        .submitLabel(.join)
                        .onSubmit { self.signed_up = true }
                    if self.signed_up.get() {
                        Text("Welcome, {self.name}!").foregroundStyle(.green)
                    }
                    Button(if self.field.get().is_none() { "Start typing" } else { "Hide the keyboard" }) {
                        self.field = if self.field.get().is_none() { Some(Field::Name) } else { None }
                    }
                }
                Section("Message", footer: "Grows up to four lines. Hold the text to move the caret, tap twice to select.") {
                    HStack(alignment: .bottom, spacing: 12) {
                        TextField("Write a message", text: $message, axis: .vertical).lineLimit(1..=4).focused($writing)
                        Button("Send") {
                            let text = self.message.get();
                            self.sent.update(|all| all.push(text));
                            self.message = "";
                        }
                        .disabled(self.message.get().trim().is_empty())
                    }
                    for text in self.sent.get() {
                        Text(text).foregroundStyle(.secondary)
                    }
                }
                Section("Long text") {
                    TextEditor(text: $notes).accessibilityLabel("Notes").frame(height: 150)
                }
                Section("Keyboards") {
                    TextField("One-time code", text: $code).keyboardType(.numberPad).textContentType(.oneTimeCode)
                    TextField("Centered", text: $name).multilineTextAlignment(.center)
                    TextField("With a border", text: $email).textFieldStyle(.roundedBorder)
                }
            }
            .scrollDismissesKeyboard(.interactively)
            .navigationTitle("Writing")
        }
    }
}
