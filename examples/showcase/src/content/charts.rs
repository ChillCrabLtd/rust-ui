//! Charts of a small café.

use rustui::prelude::*;

#[derive(Clone, PartialEq)]
struct Sale {
    day: &'static str,
    /// Days since Monday.
    number: i32,
    kind: &'static str,
    cups: f64,
}
fn sales(week: usize) -> Vec<Sale> {
    const DAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];
    const CUPS: [[[f64; 5]; 2]; 2] = [[[3.0, 5.0, 2.0, 8.0, 6.0], [2.0, 4.0, 6.0, 3.0, 7.0]], [[6.0, 4.0, 7.0, 5.0, 9.0], [4.0, 3.0, 5.0, 8.0, 2.0]]];
    let kinds = ["Tea", "Coffee"].into_iter().zip(CUPS[week]);
    let days = |(kind, cups): (&'static str, [f64; 5])| (0..5).map(move |i| Sale { day: DAYS[i], number: i as i32, kind, cups: cups[i] });
    kinds.flat_map(days).collect()
}
fn tea(week: usize) -> Vec<Sale> {
    sales(week).into_iter().filter(|s| s.kind == "Tea").collect()
}

#[view]
pub struct Bars {
    #[state(0)]
    week: usize,
    #[state]
    day: Option<String>,
}

impl View for Bars {
    fn body(self) -> impl View {
        let week = self.week.get();
        let day = self.day.get();
        let chosen = tea(week).into_iter().find(|s| day.as_deref() == Some(s.day));
        ui! {
            List {
                Section("Rest a finger on a bar", footer: "Changing the week moves the bars.") {
                    Picker(selection: $week.animation(.snappy), options: [(0, "This week"), (1, "Last week")]).pickerStyle(.segmented)
                    if let Some(Sale { day, cups, .. }) = chosen {
                        Text("{day}: {cups} cups").font(.headline)
                    } else {
                        Text("Cups of tea").font(.headline)
                    }
                    Chart(tea(week)) { |s|
                        BarMark(x: .value("Day", s.day), y: .value("Cups", s.cups))
                            .opacity(if day.as_deref().is_none_or(|d| d == s.day) { 1.0 } else { 0.3 })
                    }
                    .chartXSelection(value: $day)
                    .frame(height: 180)
                }
                Section("On top of each other") {
                    Chart(sales(week)) { |s|
                        BarMark(x: .value("Day", s.day), y: .value("Cups", s.cups)).foregroundStyle(by: .value("Kind", s.kind))
                    }
                    .frame(height: 180)
                }
                Section("Side by side") {
                    Chart(sales(week)) { |s|
                        BarMark(x: .value("Day", s.day), y: .value("Cups", s.cups))
                            .foregroundStyle(by: .value("Kind", s.kind))
                            .position(by: .value("Kind", s.kind))
                    }
                    .chartForegroundStyleScale([("Tea", Color::TEAL), ("Coffee", Color::BROWN)])
                    .frame(height: 180)
                }
                Section("To the right") {
                    Chart(tea(week)) { |s|
                        BarMark(x: .value("Cups", s.cups), y: .value("Day", s.day)).foregroundStyle(.mint)
                    }
                    .frame(height: 200)
                }
            }
            .navigationTitle("Bar charts")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
pub struct Lines {
    #[state]
    place: Option<f64>,
}

impl View for Lines {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Curves and a goal") {
                    Chart {
                        ForEach(0..5) { |i|
                            let s = tea(0)[i as usize].clone();
                            LineMark(x: .value("Day", s.number), y: .value("Cups", s.cups)).interpolationMethod(.catmullRom).symbol(.circle)
                        }
                        RuleMark(y: .value("Goal", 5))
                            .foregroundStyle(.red)
                            .lineStyle(StrokeStyle(lineWidth: 1, dash: [4]))
                            .annotation(position: .top, alignment: .leading) { Text("Goal").font(.caption).foregroundStyle(.red) }
                        if let Some(place) = self.place.get() {
                            RuleMark(x: .value("Day", place)).foregroundStyle(.gray)
                        }
                    }
                    .chartYScale(domain: 0..=10)
                    .chartXSelection(value: $place)
                    .frame(height: 180)
                }
                Section("Two lines") {
                    Chart(sales(0)) { |s|
                        LineMark(x: .value("Day", s.day), y: .value("Cups", s.cups)).foregroundStyle(by: .value("Kind", s.kind))
                    }
                    .chartXAxisLabel("Day")
                    .chartYAxisLabel("Cups")
                    .frame(height: 200)
                }
                Section("Areas") {
                    Chart(sales(1)) { |s|
                        AreaMark(x: .value("Day", s.number), y: .value("Cups", s.cups)).foregroundStyle(by: .value("Kind", s.kind))
                    }
                    .frame(height: 180)
                }
                Section("Points") {
                    Chart(sales(0)) { |s|
                        PointMark(x: .value("Day", s.number), y: .value("Cups", s.cups))
                            .foregroundStyle(by: .value("Kind", s.kind))
                            .symbol(by: .value("Kind", s.kind))
                    }
                    .frame(height: 180)
                }
                Section("Months") {
                    Chart(0..12) { |i|
                        LineMark(x: .value("Month", Date(2026, i + 1, 1)), y: .value("Rain", [60, 48, 55, 70, 92, 110, 124, 118, 96, 88, 72, 64][i as usize]))
                            .interpolationMethod(.monotone)
                            .foregroundStyle(.indigo)
                    }
                    .frame(height: 160)
                }
            }
            .navigationTitle("Lines and areas")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
pub struct Pies {
    #[state]
    angle: Option<f64>,
}

impl View for Pies {
    fn body(self) -> impl View {
        // The slice that has the finger: the first whose sum goes past it.
        let mut sum = 0.0;
        let chosen = self.angle.get().and_then(|a| {
            tea(0).into_iter().find(|s| {
                sum += s.cups;
                sum >= a
            })
        });
        let day = chosen.as_ref().map(|s| s.day);
        ui! {
            List {
                Section("Rest a finger on a slice") {
                    Chart(tea(0)) { |s|
                        SectorMark(angle: .value("Cups", s.cups), innerRadius: .ratio(0.6), angularInset: 1.5)
                            .cornerRadius(4)
                            .foregroundStyle(by: .value("Day", s.day))
                            .opacity(if day.is_none_or(|d| d == s.day) { 1.0 } else { 0.3 })
                    }
                    .chartAngleSelection(value: $angle)
                    .frame(height: 220)
                    .overlay {
                        if let Some(Sale { day, cups, .. }) = chosen {
                            VStack {
                                Text(day.to_string()).font(.title2.bold())
                                Text("{cups} cups").font(.footnote).foregroundStyle(.secondary)
                            }
                            .offset(y: -10)
                            .allowsHitTesting(false)
                        }
                    }
                }
                Section("A pie") {
                    Chart(tea(1)) { |s|
                        SectorMark(angle: .value("Cups", s.cups)).foregroundStyle(by: .value("Day", s.day))
                    }
                    .chartLegend(.hidden)
                    .frame(height: 180)
                }
            }
            .navigationTitle("Pies")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
