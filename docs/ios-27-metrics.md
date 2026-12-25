# Số đo giao diện iOS 27

Các số này lấy từ app SwiftUI chạy trên simulator iPhone 18 Pro (402 × 874 pt, 3x, iOS 27.3): kích thước đọc từ cây view, màu đọc từ điểm ảnh của ảnh chụp. RustUI dùng chúng làm chuẩn. Khi iOS đổi giao diện, đo lại rồi cập nhật ở đây trước khi sửa code.

Đơn vị là pt. "Bo liên tục" là góc bo kiểu iOS, cong sớm hơn cung tròn.

## Thanh và màn hình

| Thành phần | Số đo |
|---|---|
| Thanh điều hướng | Cao 54, không có nền. Tiêu đề lớn thêm 52, chữ 34 Bold, cách trái 16 |
| Nút trên thanh | Kính cao 44, cách mép 16; nút quay lại là hình tròn 44 chỉ có mũi tên |
| Nội dung cuộn dưới thanh | Mờ (σ ≈ 12) và nhạt đi, cắt thẳng ở đáy thanh; chỉ hiện khi tiêu đề lớn đã thu lại |
| Tab bar | Viên thuốc cao 62, cách đáy và hai bên 21. Mỗi tab cách nhau 86, vùng chọn 94 × 54; hẹp hơn thì co lại |
| Mục trong tab bar | Icon khoảng 28, chữ 10 Medium, đang chọn thì Semibold và có màu nhấn |
| Sheet lửng | Cách mép 8, bo liên tục 38, kính mờ hoàn toàn, thanh kéo 57,6 × 3,8 |
| Sheet lớn | Bắt đầu từ đáy thanh trạng thái, nền đặc, bo trên 38 |
| Alert | Rộng 320, bo 34, chữ căn trái, nút cao 48 cách nhau 8 |
| Lớp tối phía sau | Đen 20% |

## Danh sách

| Thành phần | Số đo |
|---|---|
| Nhóm | Cách hai bên 16, bo liên tục 26 |
| Hàng | Cao ít nhất 54, đệm dọc 15, đệm ngang 20 |
| Đường kẻ | Dày 1, thụt 20 cả hai bên |
| Đầu mục | Cao 42,33, chữ 17 Semibold màu phụ, không viết hoa |
| Chân mục | Chữ 13 màu phụ, cách nhóm 9 |

## Điều khiển

| Thành phần | Số đo |
|---|---|
| Toggle | 63 × 28, núm 37 × 24 cách viền 2 |
| Slider | Cao 31, rãnh 6, núm 37 × 24 |
| Stepper | 93 × 32, viên thuốc |
| Picker phân đoạn | Cao 32, vùng chọn cách viền 2, chữ 13 |
| Thanh tiến trình | Cao 4 |
| Nút nhỏ, thường, lớn | Cao 30, 36, 52; đệm ngang 10, 12, 20 |

Núm và vùng chọn là hình đặc khi để yên, thành thấu kính trong suốt khi chạm vào.

## Kính

Y là độ sáng của nền phía sau (0 đến 1), chroma là phần màu còn lại sau khi trừ Y.

| Loại | Màu sau khi qua kính |
|---|---|
| Thường, sáng | 0,52 + 0,475·Y + 0,93·chroma |
| Thường, tối | 0,126 + Y − 0,4·Y² + (1,3 − 0,4·Y)·chroma; miếng lớn nhân 0,855 |
| Trong (`clear`) | 0,126 + 0,95·Y + 1,06·chroma |
| Nhuộm màu, sáng | màu nhuộm × (0,81 + 0,19·Y) |

- **Mờ:** kính thường trộn 32% hình nét với 68% hình mờ σ ≈ 12. Miếng cao từ 120 trở lên có phần nét mờ hơn (σ ≈ 3,5). Sheet và alert không còn phần nét.
- **Khúc xạ:** hình bị kéo vào trong ở viền, `A·(1 − d/w)^2,4` với `d` là khoảng cách tới viền, `A` bằng nửa chiều cao (tối đa 50), `w` bằng 0,65 nửa chiều cao (tối đa 19).
- **Viền:** sáng ở mép trên và dưới, đường tối mảnh ở hai bên.
- **Bóng:** ở mép dưới, từ 1,2% (miếng cao 62) tới 8% (miếng cao 200).
- **Hòa vào nhau:** smooth-min bậc hai với k ≈ 0,8 × `spacing`.

Mã tương ứng: [glass.wgsl](../crates/rustui-render/src/glass.wgsl) cho màu và khúc xạ, [glass.rs](../crates/rustui-core/src/views/glass.rs) cho hành vi, [style.rs](../crates/rustui-core/src/style.rs) cho bảng màu.
