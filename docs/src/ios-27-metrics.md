# Measurements of iOS 27

These numbers come from SwiftUI apps in the iPhone 18 Pro simulator (402 × 874 pt, 3x, iOS 27.3): sizes are read from the tree of views, colours from the pixels of screenshots. They are what RustUI is measured against. When the design of iOS changes, the new numbers go here first, and the code changes after that.

The unit is pt. "Continuous" corners are those of iOS, which begin to curve earlier than an arc of a circle does.

## Bars and screens

| Component | Measurements |
|---|---|
| Navigation bar | 54 high, without a background. A large title adds 52, in 34 Bold, as far from the left as the margin of the page. Text and icon buttons in the bar are Medium |
| Subtitle (`.navigationSubtitle`) | Ordinary bar: the title in 15 Semibold, the line below in `caption` Medium in the secondary colour, both 1.2 below the centre of the bar. Large title: the bar is 21.33 higher, and the line below is in `caption` |
| Menu of the title (`.toolbarTitleMenu`) | A circle of 17.33 in the secondary background colour with a `chevron.down` in 9 Bold, 7.3 from the text; the menu opens over the title |
| `.toolbarBackground` for navigation bars | Takes the place of the blur when something scrolls under the bar, without a line; `.visible` shows it always. It also goes behind the large title, and iOS 27.3 covers that title; here the title stays visible. On iPhones it has no effect on tab bars |
| `.toolbarColorScheme(.dark)` | White text and dark glass, only in the bar |
| Scroll indicator | 3 wide, 3 from the edge of the screen (also when there is a bar beside the page), 35% black. It runs from the bottom of the top bar + 3 to the top of the bottom bar − 3, but stops before the rounded corners of the screen: 62 on the Pro Max, 59 on the Duo. Length = that distance × the height of the screen / (content + the parts under the bars) |
| Buttons in bars | Glass 44 high, 16 from the edge; the back button is a circle of 44 with only an arrow |
| Content scrolled under the bar | Only shows when the large title has collapsed, and is cut off straight at the bottom of the bar by a line of 1 pixel (10% black, or white in dark mode). Colour = 0.5 × the page background + 0.18 × a light blur (saturation 1.2) + a wide blur (σ 27, saturation 1.5) × 0.287 + 0.056; in dark mode × 0.204 + 0.03. The σ of the light blur grows from 1.1 at the bottom of the bar to 3.8 at 44 from the bottom. The content is mirrored at the bottom of the bar, so that what is below does not get in |
| Tab bar | A capsule 62 high, 21 from the bottom and from both sides. Up to 3 tabs: 86 from one tab to the next, with a selection of 94 × 54. From 4 tabs: over the whole width, with selections that overlap by 13.33 |
| Selection at rest | Light: 1.133·c − 0.203; dark: 0.84·c − 0.063, where `c` is the colour of the bar |
| Minimised tab bar | Shrinks after scrolling down 64 without a break; opens only at the top of the page or when the icon is tapped, not when scrolling back halfway. Changing the page keeps its state. A round button of 48, 28 from the edge and from the bottom, with only the icon. The search tab becomes a round button of its own on the right |
| Accessory of the tab bar | A capsule 48 high, 8 above the bar; when the bar is minimised it is between the two buttons, 14 from each |
| Bottom bar, search field | 48 high, 28 from the edges and from the bottom. With the keyboard: 8 from the edges and from the keyboard, with a round close button 12 away; the navigation bar is hidden |
| Page margin | 16, or 20 when the screen is at least 414 wide. iPhone Duo: see below |
| Items of the tab bar | An icon in 18 Medium at the `large` scale, all on one baseline, and text in 10 Medium; the selected one is Semibold and in the accent colour |
| Badge of a tab | A red capsule 20.33 high, white text of 13, horizontal padding 6; it starts 4.5 before the right edge of the icon, and its top is 4.7 above the icon |
| Paged view (`.page`) | Dots with a diameter of 7.5, 18 apart, centres 25 from the bottom; the current one is white, the others 40% white |
| Floating sheet | Laid out over the whole width `W` of the screen, then scaled to (W − 16) / W, so it is 8 from the edges. Continuous corners: 38 at the top, 54 at the bottom, concentric with the screen. `.medium` is 0.56 × the part below the status bar, `.height(h)` is h + the safe area. The glass is fully frosted. The grabber of 57.6 × 3.8 only shows when there are two or more heights. The content is in the middle of the sheet |
| Large sheet | Starts at the bottom of the status bar, with an opaque background and corners of 38 at the top |
| Alert | 320 wide, corners 34, left-aligned text that starts at 23, 18 between the parts, buttons 48 high and 8 apart, background 12.7% black (dark: 12.6% white). The message is 41.5% black (dark: 34.5% white); the delete button is #EE2D30 (dark #FF686B). The cancel button is on the left when there are two buttons, and at the bottom when there are more |
| Text field in an alert | A capsule 48 high; the first field has the cursor at once |
| Dimming behind | 20% black, 48% in dark mode |
| Menu | 250 wide, corners 34, padding 10 at the top and bottom. Rows 42 high; the centre of the icon is 40 from the left, the text 64. Dividers take 21 and are inset by 24. It covers the button that opened it: for a button in the lower half of the screen the menu opens upwards in reverse order (except for menus of a `Picker`), aligned with the leading or trailing edge of the button, or centred when the centre of the button is less than 20 from the centre of the screen. There is 21 between two groups |
| Popover, confirmation dialog | An arrow 26 wide and 13 high that touches the source view; no dimming. Confirmation dialogs are 240 wide, with the buttons in a column and without the cancel button. Without a title, the message is `body` text in the primary colour, centred |
| Checkmark in a menu | Centre 27 from the left; in a menu with rows that can be selected, all text and icons move in by another 16 |
| Section in a menu | Title 28.67 high, text in 13 Medium in the secondary colour |
| `ControlGroup` in a menu | A row 56.5 high, icons above text in 12 Medium |
| Submenu | As wide as its parent, with the title (Semibold, arrow down) exactly at the row that opened it. The parent shrinks to 0.97 around the middle of its top edge and fades to 50% |
| Context menu | The view being held grows to 1.15 times its size, and the menu is 19.5 from it |

## iPhone Duo

Measured in the iPhone Duo simulator (iOS 27.3). Folded: a window of 466 × 678. Unfolded: 951 × 669 in landscape, 669 × 951 in portrait. UIKit calls the column at the side the "vertical bar".

| Item | Measurements |
|---|---|
| Safe area | Folded, and unfolded in landscape: right 84, bottom 34, top 0. Unfolded in portrait: top 82, bottom 34, as on ordinary iPhones |
| Margins | Pages and lists: leading 20, trailing 0, which means up to the safe area; in sheets: leading 16, trailing 0 |
| Space above the first group and above the first header | 0, not 35 and 22 as on ordinary iPhones |
| Size class | Folded: horizontal compact, vertical regular. Unfolded: both regular |
| Buttons in bars | Those with only an icon are stacked in the column: a glass capsule 48 wide, 24 from the edge, with 52 from one button to the next; two pieces of glass are 12 apart; they start at 124 when unfolded, 174 when folded. When folded, the back button is there too. Buttons with text stay in the bar of the page, 48 high; beside a large title, the left button moves to the right and scrolls with the title |
| Search | A round button in the column; the field only opens when it is tapped |
| Tabs | A capsule 48 wide and 50n + 12 high, with only icons, 24 from the edge and from the bottom; the selection is 44 × 58 |
| Large title | 28 Bold at (20, 29), and the content starts at 82; it scrolls with the content. When unfolded with a back button (at y 24), it is beside the button. With a subtitle it is in `title2` Bold |
| Small title | At the start of the line, at 20, not in the centre |
| Sheet | Corners of 6 on the side of the hinge. A large sheet is 8 from every edge. `.height(200)` starts at 436 |
| `NavigationSplitView` | Unfolded in landscape, it still shows only the detail column at first |
| Window | Has to be made with `initWithWindowScene:`. If it is made with `initWithFrame:` and gets its scene later, the safe area when unfolded is that of the other orientation |

## iPad

Measured in the iPad Pro 13" simulator (1032 × 1376, iOS 27.3).

| Item | Measurements |
|---|---|
| Safe area | Top 32, bottom 20 |
| Tabs at the top | Glass 46 high, border 4, text in 17 Medium (selected: Semibold, accent colour) with horizontal padding 15.75; the search tab has only an icon |
| Sidebar of the tabs | 280 wide, rows 48 high |
| Buttons in bars | 10 from the edge |
| `NavigationSplitView` with two columns | First column 320; in a portrait window only the detail shows at first |
| `NavigationSplitView` with three columns | First column 280, the middle one 340 and a line; a landscape window shows the last two columns at first |
| First column on top of the others | When less than 450 would be left for the rest; what is behind is dimmed by 20%, and a tap there closes the column |
| Sheet | 580 × 660 in the centre; inside, the horizontal size class is compact |
| Confirmation dialog | 288 wide |
| Menu | 224 wide, corners 24, rows 38, text in Subheadline; for a button in the lower half of the screen the menu opens upwards |

## Scrolling, holding and alignment

| Item | Measurements |
|---|---|
| Bar above the keyboard (`.keyboard`) | 48 high, directly above the keyboard, 20 from both sides; glass as in toolbars |
| Holding a repeating button, `Stepper` | 5 times at intervals of 0.5 seconds, 15 times at 0.1 seconds, then every 0.05 seconds. Letting go does not run it again |
| `.buttonBorderShape(.roundedRectangle)` | Corners 6, 7, 10 for small, regular and large |
| `.buttonBorderShape(.circle)` | Diameter 25.5, 31, 47 |
| `@ScaledMetric` | In proportion to the line height of the text style, rounded to pixels |
| `pinnedViews` | A header stops exactly one `spacing` before its footer, and is then pushed away. Footers are at the bottom of the safe area |
| Scrolling in two directions | Diagonal drags work; small content is in the top left corner |
| `alignmentGuide` | Alignments of your own go through inner stacks and take the average of the views inside; `.leading` and `.top` do not |
| `.defaultFocus` | Has no effect on iPhones and iPads |
| English in Vietnam | `15 Nov 2023`, `15/11/2023, 05:13`, `12.345,6` |

## Edges, layers and placeholders

Measured on the iPhone Duo (iOS 27.3, folded: 466 × 678, safe area 84 on the right and 34 at the bottom).

| Item | Measurements |
|---|---|
| `Color` or a gradient as a view | Stops at the safe area. `.background(colour)` goes on to the edges, `.background { Color.red }` does not |
| `.safeAreaPadding` | 16 by default. Ordinary views grow by exactly the padding, as with `.padding`; scrolling content and `.ignoresSafeArea()` can use the padding |
| `.safeAreaInset` | The view is as large as its content + 8 + the bar, and does not take all the space. Bars at the left and right are offered the whole height |
| Horizontal `ScrollView` | The content goes on to the edge of the screen, through the safe area; inside a vertical `ScrollView` too |
| `.zIndex` | Compares only with views in the same container; it goes through modifiers and the bodies of your own views, but not through stacks |
| `ScrollGeometry` | `contentOffset` at rest = −(bar + margin). `contentSize` and `containerSize` do not include the margins. `visibleRect` includes the part under the bars |
| `onScrollPhaseChange` | `idle → interacting → decelerating → idle`; when code scrolls: `idle → animating → idle`. A touch alone reports nothing. Velocity is in points per millisecond |
| Text with `.redacted(.placeholder)` | One bar for each line, from the baseline to the top of the capitals (0.705 × the font size), corners 0.2 × its height, 16% of the text colour |
| Width of that bar | Every character, spaces and line breaks included, is equally wide: 7.9 at size 17, 14.07 at size 28, 17 at size 34; the weight makes no difference. Lines break anywhere, and the bar of a full line is as long as the line |
| Images with `.redacted(.placeholder)` | An icon becomes a square with sides of the font size, an image becomes its frame, at 16%. Shapes and colours stay as they are, and buttons can still be pressed |
| `.privacySensitive()` | Hides only when the reason is `.privacy`; with `.placeholder` it still shows |
| Gradient on text | Spans all the text that has the gradient, over all lines and with the underline; every icon and shape has it once for itself. Emoji keep their colours |
| Mixing colours in gradients | In the Oklab space: halfway between (255, 56, 60) and (0, 136, 255) is (171, 120, 168) |
| `Color.gradient` | From top to bottom: (47, 169, 255) → (0, 136, 255), (255, 99, 102) → (255, 56, 60), black (50, 50, 50) → black; white gets darker, down to (229, 229, 229) |
| `.foregroundStyle` around buttons | Wins over the accent colour in every button style, `Link` and `Menu`, also for delete buttons. A disabled `.bordered` button: 75% |
| `.presentationBackground` | Covers the glass of the sheet, inside the rounded corners. A glass sheet is still glass where the background is transparent |
| `.keyboardShortcut` | The first button with the matching key is chosen. Not if it is disabled or `.hidden()`, but with `.opacity(0)` it is. While a sheet is open, the keys of the page behind it do nothing. The name of a `.defaultAction` button is bolder |

`.hoverEffect` could not be measured yet: the simulators of the iPhone Duo and the 18 Pro Max answer no to `supportsPointerInteraction`. The behaviour follows Apple's documentation: `.automatic` lifts views with an opaque background and highlights transparent ones; the colours and sizes are RustUI's own choice.

## Lists

| Component | Measurements |
|---|---|
| Space between two groups | 35; 17.33 when there is a footer or a header between them, and 0 when there are both |
| `.listSectionSpacing(.compact)` | 12, and 6 beside a header or a footer; the `plain` style does not change. A number of your own adds exactly that number in every case. On a single `Section` it counts for both sides |
| `.listRowSpacing(10)` | Only between rows of the same group. Styles with cards: each row is a card with corners of 26, without separators. `grouped`: every row has lines over the whole width. `plain`: keeps the separators |
| `.scrollContentBackground(.hidden)` | The `plain` style: rows still have a white background to both edges, and only empty space and headers show what is behind |
| Group | As far from both sides as the page margin, continuous corners of 26 |
| Row | At least 54 high, vertical padding 15, horizontal padding 20. A row with a `Slider`: 61, with or without a label, on both the Duo and the Pro Max |
| `Picker` in the `.inline` style | A group of its own, with its name as the header |
| Separator | 1 thick, starts at the leftmost text of the row, ends 20 from the edge |
| Header | 42.33 high, text in 17 Semibold in the secondary colour, not in capitals |
| Footer | Text of 13 in the secondary colour, 9 from the group, with another 16 below it |
| Icon of a `Label` | In the accent colour, in a column 24 wide, with the text 40 from the left |

The other numbers were measured on the iPhone 18 Pro Max (440 × 956).

| Component | Measurements |
|---|---|
| The `grouped` style | Rows over the whole width of the screen, without rounded corners; also a line 1 thick at the start and the end of each group |
| The `plain` style | No background of its own, and the last row has a separator too. A header is 22 from the group before it, and 22 from the top if there is no large title. A footer looks like a row |
| Pinned header | Directly below the navigation bar, and the blur of the bar goes down to the end of the header. The next header pushes it away |
| Pull to refresh | A spinner 29 wide, its centre 30 below the bar, which does not move. Eight blades appear one by one while pulling from 26 to 190; at 190 it runs at once, before the finger is lifted. While it runs the content is moved down by 60 |
| Row being swiped | Background #E5E5EA (dark #2C2C2E), ends rounded by up to 27, with the page background visible behind it. No separators above or below any more |
| Swipe buttons, low rows | Capsules 8 less high than the row, 10 apart and from the edge, white text of 13 beside the icon, all as wide as the widest button |
| Swipe buttons, rows from about 70 | Only the icon on a capsule of 60 × (row height − 30), with text of 11 in the secondary colour below. Very high rows: a circle of 50 |
| Edit mode | Delete buttons and checkmarks have a diameter of 22, with their centres 32 and 72 from the edge of the group; each moves the content in by 40. The handle is 22 wide, 21 from the right. The "Edit" button becomes a round button in the accent colour with a checkmark |
| Selected row | Background #D1D1D6 (dark #3A3A3C) |
| Row being moved | Square corners, scaled to 1.028, slightly transparent, with a shadow. The group has its corners in the new order, and the empty space shows the page background |

## Controls

| Component | Measurements |
|---|---|
| Toggle | 63 × 28, knob 37 × 24 at 2 from the border |
| Slider | 31 high, track 6, knob 37 × 24 |
| Stepper | 93 × 32, a capsule; the line in the middle is 24 high, the signs are 16 Semibold, the background is darkened by 15% |
| Segmented picker | Takes 31, drawn 32 high, selection 2 from the border (dark #5A5A5F), text of 13. `.large` and `.extraLarge`: takes 48, drawn 49 high, text still 13; `.small` and `.mini` are like the regular size. Natural width: each segment is the widest label + 20 |
| Progress bar | 4 high, 4 from the label |
| Spinner | 20, small 14, large 37; the label is 8 away |
| Shadow of the knob | Slider: σ 4.5, offset 1.15, 12.5% black. Toggle: none |
| Disabled | Sliders and toggles fade to 50% |
| Picker in a row | The value in the secondary colour, a double arrow of 13; the menu opens from 8 above the text and is aligned with the right edge of the row |
| Wheel | 216 high, rows 32 apart on a cylinder with a radius of 86 (0.3726 rad for each row), text of 21. The band in the middle is 34 high, inset by 9, with text of 23.5. This is the wheel of `DatePicker`, 320 wide (see the table below). That of `Picker`: rows 31, text of 20, a band 32 high, without enlargement; the band is 4.3% black |
| Compact `DatePicker` | Capsules 36.33 high (38 when there are both a date and a time), horizontal padding 12, 4 apart; when open, the text turns to the accent colour. The calendar panel is 320 × 334, the time panel 232 × 205, 9 from the capsule, without an arrow |
| Calendar | Days in text of 20, cells 1/7 wide (45.67 high in the floating panel); the centre of the title is 35 from the top, the names of the weekdays (13 Semibold, capitals) 78.5, and the first week starts at 88.3 |
| Days of the calendar | Selected: a circle of 44 in the text colour, the number Semibold in the background colour. Today: the number in the accent colour on a circle of 13% accent colour; when selected, a circle in the accent colour and a white number |
| `Gauge` | A bar 16 high; `accessoryLinear` is 8 high, with the value in the place of the leading label; `accessoryLinearCapacity` looks like a progress bar. Circles of 58, line 5.5; the open circle leaves 90° at the bottom, and its dot has a gap around it |
| `GroupBox` | Corners 8, padding 16, a Semibold title 2 from the content |
| `ControlGroup` | A capsule 32 high, all buttons equally wide |
| Small, regular and large buttons | The line of text + 10, 14, 30; horizontal padding 10, 12, 20. Buttons with only an icon are 34.67 high. The background of `.bordered` is `secondarySystemFill`, and disabled text is 75% of the tertiary colour |
| Toggle button (`.toggleStyle(.button)`) | On: a background of 18% accent colour. Off: no background |
| `TextField` | `.roundedBorder` is 34 high, with a border of 1 pixel at 20%, corners 5, text inset by 7. Fields with several lines: 24 for each line + 7 |

**The wheels of `DatePicker`.** The columns are 5 apart, and the whole group is in the middle of 320:

| Column | Width | Text |
|---|---|---|
| Day (date only) | 49 | From 0 to 29, right-aligned |
| Month | 133 | Starts at 9, or at 0 if it is the first column |
| Year | 75 | Centred |
| Date (with a time) | 133 | Ends at 125. No comma after the weekday |
| Hour | 59; 12-hour clock: 55; with a date: 49; with a date and a 12-hour clock: 45 | From 0 to 29, right-aligned |
| Minute | 50 | Centred |
| AM, PM | 65; with a date: 51 | Centred |

- Day, month, hour and minute go round; year, date with a time, and AM/PM do not. Turning the month past December does not change the year. Turning the hour from 11 to 12 changes AM to PM and the other way round, but does not change the date.
- Every month has 31 days. Days that do not exist, and everything outside the limits, are at 23% opacity, also in the band in the middle. A wheel that stops there turns back by itself: 30 February goes to 28 February, and what is outside the limits goes to the limit.
- The label is on the left, level with the middle of the wheels, while the wheels are always 320 wide and at the right; long labels wrap. In `Form` and `List` the label is above, 4 away, with the wheels at the left.

**`SecureField`.** Dots with a diameter of 0.43 of the font size, 0.61 of the font size apart (text of 17: 7.33 and 10.33). The first dot is 1.73 from the edge of the field, and the centres are in the middle of the field. The search key of the keyboard is disabled while a search field is empty.

**A `Label` whose icon is a view.** It is 8 from the text. In lists, the icon is in the middle of the column 24 wide, and does not make the row higher.

Knobs and selections are solid at rest, and become a transparent lens when touched.

## Editing text

Measured on the iPhone Duo (iOS 27.3) with SwiftUI's `TextField` and `TextEditor`.

| Component | Measurements |
|---|---|
| Cursor | 2 × 24, rounded. In the accent colour; only in a `Form` it is (66, 107, 242) |
| Selection | 20% accent colour; only in a light `Form` it is 20% of (0, 84, 166). Every line but the last is filled over the whole width |
| Handles | The stem is 2 wide, the knob has a diameter of 16.4 and its centre 5.5 from the end of the stem. In the accent colour; only in a light `Form` they are (20, 111, 225) |
| Magnifier | A capsule of 116 × 86, its centre 75 above the line of text, enlarges 1.25 times, with refraction at the border like the lens below |
| Text being composed | An underline 2 thick in the accent colour, rounded |
| Edit menu | A capsule 45 high, text of 15, dividers 20 high |
| Single tap | The cursor goes to the nearest start or end of a word, not into the middle. Another tap at the same place opens the menu |
| Long press | The cursor follows the finger letter by letter; letting go does not open the menu |
| Scrolling | Does not hide the keyboard without `.scrollDismissesKeyboard` |

## Text

Measured on the iPhone Duo (iOS 27.3).

| Text style (at the text size `large`) | Height of one line | Each further line adds |
|---|---|---|
| `largeTitle` | 42.67 | 43 |
| `title` | 37.67 | 38 |
| `title2` | 28.33 | 30 |
| `title3` | 26 | 27 |
| `body`, `headline` | 22.33 | 24 |
| `callout` | 21.33 | 23 |
| `subheadline` | 20 | 22 |
| `footnote` | 17.67 | 20 |
| `caption` | 16.33 | 18 |
| `caption2` | 15.33 | 15 |

The numbers for all 12 text sizes are in [type_metrics.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/type_metrics.rs), and come from asking SwiftUI for the size of a `Text`. The font `.system(size:)`: 1.1934 × the size high, with the baseline at 0.952 × the size.

| Default spacing of `VStack` | Measurements |
|---|---|
| Text, then text | 2 between two lines of `body`; 0.67 above `title` |
| Another view, then text | 8; 13.33 above `title`, 5.67 above `caption` |
| Text, then another view | 12.67; 22 below `title`, 9.67 below `caption` |
| Two other views, and every `HStack` | 8 |
| `Grid` | As above, row by row |

Icons have the frame, the drawn area and the baseline of SF Symbols: [symbol_metrics.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/symbol_metrics.rs) only has sizes at 100, measured by drawing them into an image; the drawings are RustUI's own. `.imageScale`: small is 0.79 times, large 1.28 times.

| Item | Measurements |
|---|---|
| `.lineSpacing` | Height = n × line + (n − 1) × spacing; nothing is added above the first line and below the last |
| `.kerning`, `.tracking` | Added after every character, the last one included |
| `.baselineOffset(±10)` | The line is 10 higher |
| Serif, rounded, monospaced | The same line height as the ordinary font |
| Custom fonts | The line height is that of the font (Pacifico 17 → 30); it grows in proportion to the line height of the text style in `relativeTo:` |
| Underline | 0.12 × the size from the baseline, size / 17 thick (at least 1), with gaps for descenders |
| Strikethrough | Its centre is 0.255 × the size above the baseline |
| Line patterns (in units of the thickness) | `dot` 3-3 · `dash` 10-5 · `dashDot` 10-3-3-3 · `dashDotDot` 10-3-3-3-3-3 |
| Links | In the accent colour, without an underline; bare URLs, email addresses and `www.` become links too |
| Markdown | Only styles within a line; `#`, `-` and `1.` show as they are |
| `.textSelection` | A long press selects a word, with handles and a menu |
| `TextField(value:format:)` | The value changes with each key that leaves something readable, and what follows that is ignored; text and value are tidied up when the field is left (9.505 → 9.5) |
| Money | Rounds half to even (12.345 → 12.34) |

## Search and groups that open

| Item | Measurements |
|---|---|
| Suggestions | Take the place of the page as a flat list, with rows in the accent colour; after a choice they are hidden until the text changes |
| Search scopes | A glass bar 36 high with a grey selection; it shows at the first character typed, or at once with `.onSearchPresentation` |
| Button that clears the text | `xmark.circle.fill` in black |
| `DisclosureGroup` in a list | Rows 54, an arrow of 10.3 × 14 semibold in the text colour, inset by 20 for each level |
| `DisclosureGroup` elsewhere | A title 30.3 high in the accent colour, with the content directly below, centred |
| `Section(isExpanded:)` | No arrow in the `insetGrouped` style |

## Charts

| Item | Measurements |
|---|---|
| Grid | 0.5 pt, #C6C6C8 (dark #38383A); vertical lines are dashed 2-2 and go on past the labels |
| Axis labels | `caption2` in the secondary colour. The y axis is on the right, 4 away. Numbers on the x axis are to the right of their line, and the last one is left out |
| Steps | At most 5 steps, of 1, 2 or 5 × a power of 10 |
| Bars | 70% of their share of the width, corners 2 at the free end; side by side, 70% of each half |
| Lines, points | Lines 2 thick; points with a diameter of 8; symbols on lines are hollow rings |
| Legend | Dots of 8, 5 from the text, 8 apart |
| Order of colours | Blue, green, orange, purple, red, cyan, yellow |
| Horizontal bars | The names are inside the chart, at the top left. iOS 27.3 draws the names over the grid lines; here they are below the lines |
| Selection | Starts after holding for a moment or dragging sideways; lifting the finger returns it to `nil` |

## Accessibility

Measured on the iPhone Duo (466 × 678 when folded), iOS 27.3.

| Setting | Interface |
|---|---|
| Text size, in bars | Stops at `xxxLarge`: titles, buttons in bars, tab bars. Segmented pickers, calendars and wheels do not change |
| Text size, in lists | Rows and headers grow with the text, and the padding stays. From `accessibility1`, a label and its value are stacked 8 apart, except in `Toggle` and `Stepper` |
| Compact `DatePicker` at accessibility sizes | Capsules as high as the line of text + 16; date and time are stacked, aligned at the trailing edge |
| Edit mode at accessibility sizes | Delete buttons and checkmarks grow up to 1.5 times, and the content moves in by 55 |
| Menus and alerts at accessibility sizes | Menus are up to 350 wide, with text on two lines, and scroll when they are higher than the screen. Alerts are up to 370 wide, with each button on its own line |
| Bold text | Weights go up by 200, only thin ones by 100 |
| Increase contrast | The system colours are stronger; glass has a border |
| Reduce transparency | Glass becomes white, or rgb(20, 20, 21) in dark mode, with a thin border. Navigation bars are opaque, with a line at the bottom |
| Reduce motion | Menus and popovers fade in where they are instead of flowing out of the button; glass does not stretch. Pages and sheets still slide |
| Right to left | `offset`, `position`, rotation, gradients and shapes of your own are all mirrored. Circles, capsules and icons without a direction (`chevron.right` included) are not |

## The accent colour behind sheets, alerts and popovers

Only **fills** turn grey; text in the accent colour stays as it is. Menus turn nothing grey. If the app sets `.tint(..)`, only `Slider` changes its colour.

| Component | Light | Dark |
|---|---|---|
| Prominent buttons (`borderedProminent`), progress bars | #A0A0A0 | #727272 |
| Prominent glass buttons (`glassProminent`) | #BDBDBD | #616161 |
| Slider, where `L` is the lightness of the colour (0 to 1, encoded as sRGB) | 0.18 + 0.8·L | 0.02 + 0.8·L |

## The lens under a finger

Measured on the iPhone 18 Pro Max while a UI test holds a finger on the tab bar, over stripes, colour ramps and levels of grey. Distances are in pt, and are the same for every size of the lens.

| Item | Measurements |
|---|---|
| Size | Tab bar: the selection + 10.3 × 8.9 on each side. Picker: + 11.8 × 8.2. Knobs of toggles and sliders: + 10.4 × 7.1. Always a round capsule |
| Items inside | Enlarged 1.2 times around the centre of the lens, in the accent colour; outside they keep their usual colour, and the change is exactly at the border |
| The whole bar | 15 wider, and about 6% brighter |
| Refraction | The picture is taken from further out: `4.6·exp(−(d/16)^1.6)`, and 0 when `d` is below 1. In the outermost 1.2 pt, the picture folds back inwards |
| Dispersion | 7 samples along the border, 2 pt apart. Red 1-2-3 to one side, blue 1-2-3 to the other, green 1-2-3-2-1 in the middle; it fades out up to 13 pt. The knobs of toggles and sliders have no dispersion, and are 9% brighter |
| Shadow | Inside and outside, both 7 lower than the border, at most 6% strong |
| Pressing another tab | The lens flies there as soon as it is touched, with a spring of 0.28 seconds without a bounce; the tab is only chosen when the finger is lifted |
| While moving | 9 wider and 6 less high. When it stops it gets 10 to 15 higher and narrower, and takes about 0.6 seconds to settle |

## Motion

Measured on the iPhone 18 Pro Max: the curves are the values that SwiftUI gives to an `Animatable` view in each frame, the rest comes from screen recordings.

| Item | Measurements |
|---|---|
| Built-in springs (period, damping) | The default, `.spring` and `.smooth`: 0.5 and 1. `.snappy`: 0.5 and 0.85. `.bouncy`: 0.5 and 0.7. `.interactiveSpring`: 0.15 and 0.85 |
| Changing direction midway | A spring goes on with the velocity that it has. Other curves start from the value of the old animation, which is still running |
| `completion:` | Called after exactly one period of the spring, even if it still moves; called at once if nothing changes |
| Changing pages | A spring of 0.3 without a bounce; the page below moves back by 30% and is dimmed by 10%. The moving page has corners of 62, like the screen. Swiping back works from anywhere |
| Navigation bar when the page changes | The glass stays in place and changes shape, and halfway it is 4 larger on each side. The old buttons blur away first, and the new ones become clear after that; the title slides with the page. While the finger is still dragging, the buttons do not change yet |
| Page that opens from a card (`.zoom`) | In: a spring of 0.35 without a bounce; out: 0.32 and 0.92. The page is scaled by its width, aligned at the top, and clipped to the frame. The page below shrinks to 0.92 and is dimmed by 15% |
| Dragging that page down | The page stays under the finger, and gets smaller by 0.64 × (distance dragged / height of the screen) |
| `.numericText` | Each further digit starts 0.1 seconds later, and rolls by about 0.42 of the font size while blurred; it does not follow the duration of `withAnimation` |
| Ordinary text that changes in an animation | The old text fades into the new text |
| `.scrollTransition` | Follows the visible part of the view in the safe area, through the curve `easeInOut` |
| Transition | `.scale` shrinks to 0 and does not fade. `.slide` comes in from the start of the line and leaves at its end. A new view appears in its place even while its container is still moving |

## Gestures

| Item | Measurements |
|---|---|
| Tap | Waits 0.35 seconds if a second tap is still possible for something inside |
| Dragging to scroll | The first 10 pt do not scroll: when the finger moves 30, the page moves 20 |
| Drags inside a `ScrollView` | `.gesture`, `.highPriorityGesture` and even `.simultaneousGesture` on a child view keep the finger, and the page does not scroll. "Simultaneous" only means the gestures of the content inside |
| The first `translation` | Counts from where the finger came down, without taking off the first 10 pt |
| Long press, then drag | `.first(true)` as soon as it is touched, `.second(true, nil)` when the time is up |
| Drag and drop | Hold for 0.5 seconds; the view grows to 1.12 with a shadow, and once it leaves its place it is at 1.07 and 80% opacity. The original stays where it was. Dropped on a target, it shrinks to 0.65 and fades out |

## Native views in SwiftUI

Measured with `UIViewRepresentable` on iOS 27.3, for each direction:

| Case | Size |
|---|---|
| No size of its own (`noIntrinsicMetric`) | Takes everything that is offered; 0 with `fixedSize()` |
| Content hugging priority from 750 | Not larger than its own size |
| Content hugging priority below 750, such as `UILabel` (251) | Stretches to everything that is offered |
| Compression resistance priority from 750, such as `UILabel` | Not smaller than its own size, and overflows if there is not enough space |
| Compression resistance priority below 750 | Shrinks to what is offered |

## Effects

| Item | Measurements |
|---|---|
| `.blur(radius:)`, `.shadow(radius:)` | The radius is σ |
| `.shadow` on a view with several layers | Everything that is drawn has its own shadow, so text casts a shadow on its own background; `.compositingGroup()` joins them into one |
| `.saturation`, `.grayscale` | Luminance 0.2126 / 0.7152 / 0.0722 |
| `.hueRotation` | The matrix of SVG and CSS |
| `rotation3DEffect` | The eye is (longest side of the view / `perspective`) away from the view |
| Materials | Blur σ ≈ 23. Colour = the lightness from the table below + chroma × factor |
| Soft edge while scrolling | Starts 24 before the bar, and gets steadily stronger until it is almost complete after 80 (top) or 108 (bottom). Automatic edges: hard at the top, none at the bottom |
| Continuous corners | Apple's curve, which starts at 1.528665 times the radius from the corner. Glass uses the power curve nearest to it, off by at most 0.3% of the radius |

The lightness after a material, when the lightness of the background is 0, ¼, ½, ¾ and 1:

| Material | Light | Factor | Dark | Factor |
|---|---|---|---|---|
| `ultraThin` | 0.345 · 0.51 · 0.667 · 0.82 · 0.96 | 0.55 | 0.121 · 0.25 · 0.391 · 0.536 · 0.693 | 0.545 |
| `thin` | 0.555 · 0.684 · 0.786 · 0.873 · 0.959 | 0.544 | 0.12 · 0.214 · 0.296 · 0.382 · 0.488 | 0.535 |
| `regular` | 0.775 · 0.818 · 0.88 · 0.935 · 0.963 | 0.38 | 0.122 · 0.208 · 0.251 · 0.278 · 0.325 | 0.38 |
| `thick`, `ultraThick` | 0.915 · 0.926 · 0.95 · 0.966 · 0.962 | 0.18 | 0.122 · 0.154 · 0.166 · 0.162 · 0.146 | 0.184 |
| `bar` | 0.701 · 0.826 · 0.94 · 1 · 0.972 | 0.28 | 0.075 · 0.234 · 0.293 · 0.313 · 0.344 | 0.505 |

## Icon effects

Measured from video at 60 frames per second, with `circle.fill` and `minus` at size 120.

| `.symbolEffect` | Measurements |
|---|---|
| `.bounce` | Takes 0.68 seconds. Grows to 1.25 times at 0.19 seconds, shrinks to 0.91 at 0.41 seconds, then returns to 1. `.bounce.down` is the reverse: 0.75, then 1.11 |
| `.pulse` | Opacity 0.65 + 0.35·cos(πt): from 1 down to 0.3 and back to 1 in 2 seconds |
| `.rotate` with `value:` | One turn in 2 seconds, with the curve (0.25, 0.25, 0.25, 1) |
| `.rotate` with `isActive:` | The first turn takes 2.5 seconds, with the curve (0.34, 0.01, 0.88, 0.83), then a steady 180° per second |
| When turned off | `.pulse` finishes its period. `.rotate` finishes the turn, then adds one that slows down over 2.5 seconds, which is the first turn in reverse |
| Value that changes while it runs | The next one waits until the one before has finished |

## Glass

Y is the lightness of the background (0 to 1), chroma is the part of the colour that is left after subtracting Y.

| Kind | Colour after passing through the glass |
|---|---|
| Regular, light | 0.5235 + 0.505·Y − 0.035·Y² + 0.93·chroma; large pieces add (0.01 + 0.07·Y·(1 − Y))·a |
| Regular, dark | 0.126 + Y − 0.4·Y² + (1.3 − 0.4·Y)·chroma; large pieces multiply by 1 − 0.3·Y·b, sheets by 1 − 0.19·Y |
| Clear (`clear`) | 0.126 + 0.95·Y + 1.06·chroma |
| Tinted, light | tint colour × (0.81 + 0.19·Y) |

- **Large pieces:** with `h` as half the height, `a` goes from 0 at h = 31 to 1 at h = 75, and `b` from 0 at h = 36 to 1 at h = 52. Measured on pieces 31 to 200 high with five levels of grey. Alerts, menus and popovers do the same; sheets do not.
- **Rows on glass sheets:** exactly 15/255 darker than the sheet in light mode, exactly 15/255 brighter in dark mode, whatever is behind.
- **Blur:** a blurred picture with σ ≈ 12, plus 54% of the sharp details that are **brighter** than it (light glass) or 50% of those that are **darker** than it (dark glass). The details stay as sharp as they are. In pieces from 120 high, the details are blurred more (σ ≈ 3.5). Sheets and alerts have no sharp details left.
- **Refraction:** the picture is pulled inwards at the border, by `A·(1 − d/w)^2.4`, where `d` is the distance to the border, `A` is half the height (at most 50), and `w` is 0.65 of half the height (at most 19).
- **Border:** bright at the top and bottom edges, with a thin dark line at both sides.
- **Shadow:** at the bottom edge, from 1.2% (a piece 62 high) to 8% (a piece 200 high).
- **Merging:** a quadratic smooth-min with k ≈ 0.8 × `spacing`.

The code for this: [glass.wgsl](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-render/src/glass.wgsl) for colour and refraction, [glass.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/views/glass.rs) for behaviour, [style.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/style.rs) for the palette.
