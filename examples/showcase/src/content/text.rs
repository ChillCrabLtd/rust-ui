//! Text with looks of its own.

use crate::app_resources::*;
use rustui::prelude::*;

#[view]
pub struct Styled {
    #[state]
    opened: String,
}

impl View for Styled {
    fn body(self) -> impl View {
        let last = self.opened;
        let open = OpenUrlAction::new(move |url| last.set(url));
        let mut tea = AttributedString("Any part can have a look of its own");
        if let Some(range) = tea.range_of("a look") {
            tea.update(range, |a| {
                (a.font, a.foreground_color) = (Some(Font::TITLE3.bold()), Some(Color::PURPLE));
                a.background_color = Some(Color::PURPLE.opacity(0.15));
            });
        }
        let star = Image::system("star.fill");
        ui! {
            List {
                Section("Markdown in text", footer: "The links say where they lead instead of going there.") {
                    Text("**Bold**, *italic*, ***both***, `code` and ~~gone~~")
                    Text("Read about [springs](https://example.com/springs) or go to https://example.com.")
                    if !self.opened.get().is_empty() {
                        LabeledContent("Opened", value: self.opened.get())
                    }
                }
                Section("Pieces") {
                    Text(tea)
                    Text("Rate it {star} or draw a {Image(.crab)}").font(.title3)
                    Text("Joined ") + Text("with ").bold() + Text("a plus").foregroundStyle(.orange)
                }
                Section("Lines and spaces") {
                    HStack(spacing: 14) {
                        Text("Under").underline()
                        Text("Dots").underline(pattern: .dot)
                        Text("Dashes").underline(pattern: .dash, color: .red)
                        Text("Through").strikethrough(color: .blue)
                    }
                    Text("Wide letters").tracking(4)
                    Text("Water is H") + Text("2").font(.caption).baselineOffset(-4) + Text("O")
                    Text("Capitals, whatever is written").textCase(.uppercase).font(.footnote)
                }
                Section("Hold to select") {
                    Text("Every word of this text can be selected and **copied**, but not changed.").textSelection(.enabled)
                }
            }
            .environment(open)
            .navigationTitle("Styled text")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
pub struct Fonts {}

impl View for Fonts {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("A font of the app", footer: "Pacifico is a file in resources/fonts. It grows with the text size.") {
                    Text("Hello from the beach").font(.custom("Pacifico", size: 28, relativeTo: .title))
                    Text("Xin chào từ bãi biển").font(.custom("Pacifico", size: 20))
                }
                Section("Designs", footer: "The letters of the system, which differ between platforms.") {
                    Text("Rounded").fontDesign(.rounded)
                    Text("With serifs").fontDesign(.serif)
                    Text("0123 Monospaced").monospaced()
                    Text("Large and serif").font(.system(.title, design: .serif))
                }
                Section("Widths") {
                    Text("Compressed").fontWidth(.compressed)
                    Text("Condensed").fontWidth(.condensed)
                    Text("Expanded").fontWidth(.expanded)
                }
            }
            .navigationTitle("Fonts")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
pub struct Fitting {
    #[state(220.0)]
    width: f64,
}

impl View for Fitting {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Make it narrow") {
                    Slider(value: $width, in: 90.0..=300.0) { Text("Width") }
                }
                Section("One line") {
                    Fitted("Letters get smaller", self.width.get()).minimumScaleFactor(0.5)
                    Fitted("Dots at the start of it", self.width.get()).truncationMode(.head)
                    Fitted("Dots in the middle of it", self.width.get()).truncationMode(.middle)
                    Fitted("Dots at the end of it all", self.width.get())
                }
                Section("Space between lines") {
                    Text("More room between lines makes long text easier to read.").lineSpacing(10).frame(maxWidth: self.width.get(), alignment: .leading)
                }
                Section("Space for three lines") {
                    Text("Only one").lineLimit(3, reservesSpace: true)
                }
            }
            .navigationTitle("Text that fits")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
#[view]
struct Fitted {
    text: &'static str,
    width: f64,
}
impl View for Fitted {
    fn body(self) -> impl View {
        ui! { Text(self.text).lineLimit(1).frame(maxWidth: self.width, alignment: .leading).border(.separator, width: 1) }
    }
}
