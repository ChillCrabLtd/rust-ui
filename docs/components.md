# Components

What the views look like, with the code that makes them. In dark mode this page shows them in dark mode.

The pictures are drawn by RustUI from the code on this page: `cargo run -p guide-check --example pictures` makes them again.

## Text

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/text-dark.png"><img src="pictures/text.png" width="360" alt="Text"></picture>

<!-- view: -->
```rust
Text("Large title").font(.largeTitle.bold())
Text("A headline").font(.headline)
Text("Text with **bold** words and [a link](https://example.com)")
Text("Smaller and paler").font(.footnote).foregroundStyle(.secondary)
```

## Label

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/label-dark.png"><img src="pictures/label.png" width="360" alt="Label"></picture>

<!-- view: -->
```rust
HStack(spacing: 24) {
    Label("Rain", systemImage: "cloud")
    Label("Favourites", systemImage: "heart.fill").foregroundStyle(.pink)
}
HStack(spacing: 18) {
    ForEach(["star.fill", "bell", "calendar", "paperplane.fill", "gearshape", "map"]) { |name| Image(systemName: name) }
}
.font(.title2)
.foregroundStyle(.indigo)
```

## Button

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/button-dark.png"><img src="pictures/button.png" width="360" alt="Button"></picture>

<!-- view: -->
```rust
Button("Prominent") {}.buttonStyle(.borderedProminent)
HStack(spacing: 12) {
    Button("Bordered") {}.buttonStyle(.bordered)
    Button("Delete", systemImage: "trash", role: .destructive) {}.buttonStyle(.bordered)
}
HStack(spacing: 12) {
    Button("Plain") {}
    Button("Add", systemImage: "plus") {}.buttonStyle(.glass)
}
```

## Toggle

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/toggle-dark.png"><img src="pictures/toggle.png" width="360" alt="Toggle"></picture>

<!-- view: #[state(true)] sound: bool, #[state(false)] wifi: bool -->
```rust
Toggle("Sound", isOn: $sound)
Toggle("Wi-Fi", isOn: $wifi)
```

## Slider

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/slider-dark.png"><img src="pictures/slider.png" width="360" alt="Slider"></picture>

<!-- view: #[state(0.4)] volume: f64 -->
```rust
Slider(value: $volume, in: 0.0..=1.0)
```

## Stepper

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/stepper-dark.png"><img src="pictures/stepper.png" width="360" alt="Stepper"></picture>

<!-- view: #[state(2)] guests: i32 -->
```rust
Stepper("{self.guests} guests", value: $guests, in: 1..=9)
```

## Picker

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/picker-dark.png"><img src="pictures/picker.png" width="360" alt="Picker"></picture>

<!-- view: #[state(1)] size: i32 -->
```rust
Picker("Size", selection: $size) {
    Text("Small").tag(1)
    Text("Medium").tag(2)
    Text("Large").tag(3)
}
.pickerStyle(.segmented)
Picker("Size", selection: $size) { Text("Small").tag(1); Text("Medium").tag(2) }
```

## DatePicker

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/datepicker-dark.png"><img src="pictures/datepicker.png" width="360" alt="DatePicker"></picture>

<!-- view: #[state(Date(2026, 3, 18).at(9, 30))] day: Date -->
```rust
DatePicker("Departure", selection: $day)
DatePicker("Departure", selection: $day, displayedComponents: [.date]).datePickerStyle(.graphical)
```

## TextField

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/textfield-dark.png"><img src="pictures/textfield.png" width="360" alt="TextField"></picture>

<!-- view: #[state] name: String, #[state("Hanoi")] town: String -->
```rust
TextField("Name", text: $name).textFieldStyle(.roundedBorder)
TextField("Town", text: $town).textFieldStyle(.roundedBorder)
```

## ProgressView

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/progressview-dark.png"><img src="pictures/progressview.png" width="360" alt="ProgressView"></picture>

<!-- view: -->
```rust
ProgressView(value: 0.6)
ProgressView("Loading")
```

## Gauge

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/gauge-dark.png"><img src="pictures/gauge.png" width="360" alt="Gauge"></picture>

<!-- view: -->
```rust
Gauge(value: 0.7, in: 0.0..=1.0) { Text("Battery") }
HStack(spacing: 24) {
    Gauge(value: 21.0, in: 0.0..=40.0) { Text("°C") } currentValueLabel: { Text("21") }.gaugeStyle(.accessoryCircular)
    Gauge(value: 0.7, in: 0.0..=1.0) { Text("%") } currentValueLabel: { Text("70") }.gaugeStyle(.accessoryCircularCapacity).tint(.green)
}
```

## List

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/list-dark.png"><img src="pictures/list.png" width="360" alt="List"></picture>

<!-- view: -->
```rust
List {
    Section("Today") {
        Label("Milk", systemImage: "cart")
        Label("Letters", systemImage: "envelope").badge(3)
        LabeledContent("Price", value: "4 €")
    }
    Section(footer: "Rows are made as they come into view.") {
        NavigationLink("Settings") { Text("Settings") }
    }
}
.frame(height: 330)
```

## NavigationStack

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/navigationstack-dark.png"><img src="pictures/navigationstack.png" width="360" alt="NavigationStack"></picture>

<!-- view: -->
```rust
NavigationStack {
    List { ForEach(["Hanoi", "Da Nang", "Hue"]) { |city| NavigationLink(city) { Text(city) } } }
        .navigationTitle("Cities")
        .toolbar { Button("Add", systemImage: "plus") {} }
}
.frame(height: 330)
```

## TabView

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/tabview-dark.png"><img src="pictures/tabview.png" width="360" alt="TabView"></picture>

<!-- view: #[state(0)] tab: i32 -->
```rust
TabView(selection: $tab) {
    Tab("Home", systemImage: "house", value: 0) { Text("At home") }
    Tab("Post", systemImage: "envelope", value: 1) { Text("Post") }.badge(2)
    Tab("Settings", systemImage: "gearshape", value: 2) { Text("Settings") }
}
.frame(height: 200)
```

## DisclosureGroup

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/disclosuregroup-dark.png"><img src="pictures/disclosuregroup.png" width="360" alt="DisclosureGroup"></picture>

<!-- view: #[state(true)] open: bool -->
```rust
DisclosureGroup("Details", isExpanded: $open) {
    LabeledContent("Weight", value: "2 kg")
    LabeledContent("Colour", value: "Orange")
}
```

## GroupBox

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/groupbox-dark.png"><img src="pictures/groupbox.png" width="360" alt="GroupBox"></picture>

<!-- view: -->
```rust
GroupBox("Address") { Text("1 Beach Road") }
```

## ContentUnavailableView

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/contentunavailableview-dark.png"><img src="pictures/contentunavailableview.png" width="360" alt="ContentUnavailableView"></picture>

<!-- view: -->
```rust
ContentUnavailableView("No mail", systemImage: "tray", description: "New messages show up here.").frame(height: 190)
```

## Grid

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/grid-dark.png"><img src="pictures/grid.png" width="360" alt="Grid"></picture>

<!-- view: -->
```rust
Grid(alignment: .leading, horizontalSpacing: 24, verticalSpacing: 8) {
    GridRow { Text("Name"); Text("Legs"); Text("Speed") }.font(.headline)
    GridRow { Text("Crab"); Text("10"); Text("4 m/s") }
    GridRow { Text("Turtle"); Text("4"); Text("0.3 m/s") }
}
```

## Chart

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/chart-dark.png"><img src="pictures/chart.png" width="360" alt="Chart"></picture>

<!-- view: -->
```rust
Chart([("Mon", 3), ("Tue", 5), ("Wed", 4), ("Thu", 7), ("Fri", 6)]) { |day|
    BarMark(x: .value("Day", day.0), y: .value("Cups", day.1)).foregroundStyle(.teal)
}
.frame(height: 180)
```

## Shapes

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/shapes-dark.png"><img src="pictures/shapes.png" width="360" alt="Shapes"></picture>

<!-- view: -->
```rust
HStack(spacing: 16) {
    Circle().fill(.orange).frame(width: 60, height: 60)
    RoundedRectangle(cornerRadius: 16).stroke(.blue, lineWidth: 4).frame(width: 60, height: 60)
    Capsule().fill(LinearGradient(colors: [.pink, .purple], startPoint: .leading, endPoint: .trailing)).frame(width: 90, height: 60)
    Circle().trim(from: 0.0, to: 0.7).stroke(.green, style: StrokeStyle(lineWidth: 8, lineCap: .round)).frame(width: 52, height: 52)
}
```

## Glass

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/glass-dark.png"><img src="pictures/glass.png" width="360" alt="Glass"></picture>

<!-- view: -->
```rust
Text("Liquid Glass").font(.headline).padding(20).glassEffect().padding(30)
    .background(LinearGradient(colors: [.orange, .pink, .purple], startPoint: .topLeading, endPoint: .bottomTrailing), in: .rect(cornerRadius: 24))
```

## Material

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/material-dark.png"><img src="pictures/material.png" width="360" alt="Material"></picture>

<!-- view: -->
```rust
Text("Thin material").padding(20).background(.thinMaterial, in: .rect(cornerRadius: 16)).padding(24)
    .background(LinearGradient(colors: [.teal, .indigo], startPoint: .top, endPoint: .bottom), in: .rect(cornerRadius: 24))
```

## Canvas

<picture><source media="(prefers-color-scheme: dark)" srcset="pictures/canvas-dark.png"><img src="pictures/canvas.png" width="360" alt="Canvas"></picture>

<!-- view: -->
```rust
Canvas { |cx, size|
    for i in 0..24 {
        let x = f64::from(i) / 23.0 * size.width;
        let y = size.height / 2.0 + (x / 26.0).sin() * 30.0;
        cx.fill(Rect::new(x - 4.0, y - 4.0, x + 4.0, y + 4.0), Color::ORANGE);
    }
}
.frame(height: 90)
```
