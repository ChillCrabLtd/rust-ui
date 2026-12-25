# Số đo giao diện iOS 27

Các số này lấy từ app SwiftUI chạy trên simulator iPhone 18 Pro (402 × 874 pt, 3x, iOS 27.3): kích thước đọc từ cây view, màu đọc từ điểm ảnh của ảnh chụp. RustUI dùng chúng làm chuẩn. Khi iOS đổi giao diện, đo lại rồi cập nhật ở đây trước khi sửa code.

Đơn vị là pt. "Bo liên tục" là góc bo kiểu iOS, cong sớm hơn cung tròn.

## Thanh và màn hình

| Thành phần | Số đo |
|---|---|
| Thanh điều hướng | Cao 54, không có nền. Tiêu đề lớn thêm 52, chữ 34 Bold, cách trái 16 |
| Nút trên thanh | Kính cao 44, cách mép 16; nút quay lại là hình tròn 44 chỉ có mũi tên |
| Nội dung cuộn dưới thanh | Mờ (σ ≈ 12) và nhạt đi, cắt thẳng ở đáy thanh; chỉ hiện khi tiêu đề lớn đã thu lại |
| Tab bar | Viên thuốc cao 62, cách đáy và hai bên 21. Tới 3 tab: mỗi tab cách nhau 86, vùng chọn 94 × 54. Từ 4 tab: trải hết bề ngang, vùng chọn phủ lên nhau 13,33 |
| Vùng chọn khi để yên | Sáng: 1,133·c − 0,203; tối: 0,84·c − 0,063, với `c` là màu của thanh |
| Tab bar thu nhỏ | Nút tròn 48 cách mép và đáy 28, chỉ còn icon. Tab tìm kiếm thành nút tròn riêng bên phải |
| Phụ kiện của tab bar | Viên thuốc cao 48, trên thanh 8; khi thanh thu nhỏ thì nằm giữa hai nút, cách mỗi nút 14 |
| Thanh đáy, ô tìm kiếm | Cao 48, cách mép và đáy 28. Khi có bàn phím: cách mép và bàn phím 8, thêm nút đóng tròn cách 12; thanh điều hướng ẩn đi |
| Lề trang | 16, hoặc 20 khi màn hình rộng từ 414 |
| Mục trong tab bar | Icon khoảng 28, chữ 10 Medium, đang chọn thì Semibold và có màu nhấn |
| Sheet lửng | Cách mép 8, bo liên tục 38, kính mờ hoàn toàn, thanh kéo 57,6 × 3,8 |
| Sheet lớn | Bắt đầu từ đáy thanh trạng thái, nền đặc, bo trên 38 |
| Alert | Rộng 320, bo 34, chữ căn trái, nút cao 48 cách nhau 8 |
| Lớp tối phía sau | Đen 20% |
| Menu | Rộng 250, bo 34, đệm trên dưới 10. Hàng cao 42; tâm icon cách trái 40, chữ cách trái 64. Vạch chia cao 22, thụt 24. Che đúng chỗ nút đã mở nó |
| Popover, hộp xác nhận | Mũi tên rộng 26, cao 13, chạm vào view gốc; không có lớp tối. Hộp xác nhận rộng 240, nút xếp dọc |
| Context menu | View được giữ phóng 1,15 lần, menu cách nó 19,5 |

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

## Soạn văn bản

Đo trên iPhone Duo (iOS 27.3) với `TextField` và `TextEditor` của SwiftUI.

| Thành phần | Số đo |
|---|---|
| Con trỏ | 2 × 24, bo tròn. Màu nhấn; riêng trong `Form` là (66, 107, 242) |
| Vùng chọn | Màu nhấn 20%; riêng trong `Form` sáng là (0, 84, 166) 20%. Mọi dòng trừ dòng cuối tô hết bề ngang |
| Tay cầm | Cọng rộng 2, núm đường kính 16,4 có tâm cách đầu cọng 5,5. Màu nhấn; riêng trong `Form` sáng là (20, 111, 225) |
| Kính lúp | Viên thuốc 116 × 86, tâm cao hơn dòng chữ 75, phóng 1,25, viền khúc xạ như thấu kính bên dưới |
| Chữ đang soạn | Gạch chân dày 2 màu nhấn, bo tròn |
| Menu sửa | Viên thuốc cao 45, chữ 15, vạch chia cao 20 |
| Một chạm | Con trỏ tới đầu hoặc cuối từ gần nhất, không vào giữa từ. Chạm lại đúng chỗ thì mở menu |
| Nhấn giữ | Con trỏ theo ngón tay tới từng chữ cái; thả ra không mở menu |
| Cuộn | Không ẩn bàn phím nếu không có `.scrollDismissesKeyboard` |

## Thấu kính khi giữ ngón tay

Đo trên iPhone 18 Pro Max khi UI test giữ ngón tay trên tab bar, nền là sọc, dải màu và các mức xám. Khoảng cách tính bằng pt và như nhau với mọi cỡ thấu kính.

| Mục | Số đo |
|---|---|
| Kích thước | Tab bar: vùng chọn + 10,3 × 8,9 mỗi phía. Picker: + 11,8 × 8,2. Núm toggle và slider: + 10,4 × 7,1. Luôn là viên thuốc tròn |
| Mục bên trong | Phóng 1,2 lần quanh tâm thấu kính, màu nhấn; bên ngoài giữ màu thường, ranh giới đúng ở viền |
| Cả thanh | Rộng thêm 15, sáng thêm khoảng 6% |
| Khúc xạ | Hình lấy từ phía ngoài: `4,6·exp(−(d/16)^1,6)`, bằng 0 khi `d` dưới 1. Ở 1,2 pt ngoài cùng, hình gập ngược vào trong |
| Tán sắc | 7 mẫu dọc theo viền, cách nhau 2 pt. Đỏ 1‑2‑3 về một phía, lam 1‑2‑3 về phía kia, lục 1‑2‑3‑2‑1 ở giữa; nhạt dần tới 13 pt. Núm toggle và slider không tán sắc, và sáng thêm 9% |
| Bóng | Trong và ngoài đều thấp hơn viền 7, đậm nhất 6% |
| Nhấn tab khác | Thấu kính bay tới ngay khi chạm, lò xo 0,28 giây không nảy; chỉ chọn khi nhấc tay |
| Khi chạy | Rộng thêm 9, thấp đi 6. Khi dừng thì cao thêm 10 đến 15 và hẹp lại, khoảng 0,6 giây mới hết |

## Kính

Y là độ sáng của nền phía sau (0 đến 1), chroma là phần màu còn lại sau khi trừ Y.

| Loại | Màu sau khi qua kính |
|---|---|
| Thường, sáng | 0,52 + 0,475·Y + 0,93·chroma |
| Thường, tối | 0,126 + Y − 0,4·Y² + (1,3 − 0,4·Y)·chroma; miếng lớn nhân 0,855 |
| Trong (`clear`) | 0,126 + 0,95·Y + 1,06·chroma |
| Nhuộm màu, sáng | màu nhuộm × (0,81 + 0,19·Y) |

- **Mờ:** hình mờ σ ≈ 12, cộng 54% phần nét **sáng hơn** nó (kính sáng) hoặc 50% phần nét **tối hơn** nó (kính tối). Phần nét giữ nguyên độ sắc. Miếng cao từ 120 trở lên có phần nét mờ hơn (σ ≈ 3,5). Sheet và alert không còn phần nét.
- **Khúc xạ:** hình bị kéo vào trong ở viền, `A·(1 − d/w)^2,4` với `d` là khoảng cách tới viền, `A` bằng nửa chiều cao (tối đa 50), `w` bằng 0,65 nửa chiều cao (tối đa 19).
- **Viền:** sáng ở mép trên và dưới, đường tối mảnh ở hai bên.
- **Bóng:** ở mép dưới, từ 1,2% (miếng cao 62) tới 8% (miếng cao 200).
- **Hòa vào nhau:** smooth-min bậc hai với k ≈ 0,8 × `spacing`.

Mã tương ứng: [glass.wgsl](../crates/rustui-render/src/glass.wgsl) cho màu và khúc xạ, [glass.rs](../crates/rustui-core/src/views/glass.rs) cho hành vi, [style.rs](../crates/rustui-core/src/style.rs) cho bảng màu.
