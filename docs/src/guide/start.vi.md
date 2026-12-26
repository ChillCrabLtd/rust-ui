# Bắt đầu

Bạn cần [Rust](https://rustup.rs) từ 1.96 trở lên. App chạy được trong một cửa sổ trên máy tính, nên chưa cần điện thoại hay simulator.

```sh
cargo install --git https://github.com/ChillCrabLtd/rust-ui cargo-rustui
cargo rustui doctor
cargo rustui new notes
cd notes
cargo rustui run --hot
```

`doctor` cho biết còn thiếu gì để làm app iOS và Android, và cách cài. `--hot` đưa những gì bạn vừa lưu vào app đang chạy trong khoảng một giây mà không mất trạng thái; cách này cần máy Mac. Ở máy khác dùng `--watch`, app sẽ khởi động lại.

Để chạy trên simulator hoặc emulator:

```sh
rustup target add aarch64-apple-ios-sim
cargo rustui ios --hot

rustup target add aarch64-linux-android
cargo rustui android
```

## Một view

App được ghép từ các view. Mỗi view là một struct có `#[view]`, và hàm `body` nói nó trông thế nào:

```rust
use rustui::prelude::*;

#[view]
pub struct Counter {
    title: String,
    #[state(0)]
    count: i32,
}

impl View for Counter {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 12) {
                Text("{self.title}: {self.count}").font(.title)
                Button("Thêm một") { self.count += 1 }
                    .buttonStyle(.borderedProminent)
            }
        }
    }
}
```

- `title` do nơi dùng view đưa vào: `Counter("Táo")`.
- `count` có `#[state]`, nên thuộc về chính view này và bắt đầu từ 0.
- Bên trong `ui!` bạn viết như SwiftUI. Giữa các view không có dấu phẩy hay chấm phẩy. Modifier như `.font(.title)` đứng sau view và trả về một view mới, nên thứ tự có ý nghĩa.
- Khi `count` đổi, `body` chạy lại và màn hình đổi theo. Bạn không bao giờ phải tự cập nhật màn hình.

View đầu tiên của app được khai báo bằng `app!`, macro này tạo các hàm để khởi động:

```rust,ignore
rustui::app!(Counter("Táo"));
```

## Macro làm gì

`ui!` chỉ dịch cú pháp. Mọi thứ đều có cách viết Rust thường:

```rust
use rustui::prelude::*;

fn title(text: &str) -> impl View {
    Text(text.to_string()).font(Font::TITLE).padding(16)
}
```

- `spacing: 12` là phương thức `.spacing(12)`; tên `camelCase` là `snake_case` trong Rust.
- `.title` là hằng số của kiểu được chờ ở chỗ đó, ở đây là `Font::TITLE`.
- `$count` là một binding: thứ vừa đọc vừa đổi được `count`.
- `if`, `match` và `for` chứa các view trong ngoặc nhọn.
- `{ mot_ham() }` đặt một biểu thức Rust trả về view vào chỗ đó.

Khi viết sai, trình biên dịch báo đúng chỗ sai và cách sửa.

## Xem mà không cần chạy app

Hàm có `#[preview]` trả về một view kèm dữ liệu mẫu:

```rust
use rustui::prelude::*;

#[preview]
fn a_label() -> impl View {
    ui! { Label("Mưa", systemImage: "cloud") }
}
```

`cargo rustui preview --watch` vẽ tất cả, sáng và tối, mỗi khi bạn lưu file.

## Đọc tiếp

Các hướng dẫn còn lại viết bằng tiếng Anh đơn giản: [state và dữ liệu](state.md), [layout](layout.md), [danh sách và điều hướng](lists.md), [chữ và nhập liệu](text.md), [tài nguyên và ngôn ngữ](resources.md), [chuyển động và cử chỉ](animation.md), [mạng và lưu trữ](network.md), [test](testing.md), [phát hành](shipping.md).
