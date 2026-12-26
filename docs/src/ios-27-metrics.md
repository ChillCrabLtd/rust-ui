# Số đo giao diện iOS 27

Các số này lấy từ app SwiftUI chạy trên simulator iPhone 18 Pro (402 × 874 pt, 3x, iOS 27.3): kích thước đọc từ cây view, màu đọc từ điểm ảnh của ảnh chụp. RustUI dùng chúng làm chuẩn. Khi iOS đổi giao diện, đo lại rồi cập nhật ở đây trước khi sửa code.

Đơn vị là pt. "Bo liên tục" là góc bo kiểu iOS, cong sớm hơn cung tròn.

## Thanh và màn hình

| Thành phần | Số đo |
|---|---|
| Thanh điều hướng | Cao 54, không có nền. Tiêu đề lớn thêm 52, chữ 34 Bold, cách trái bằng lề trang. Nút chữ và icon trên thanh là Medium |
| Tiêu đề phụ (`.navigationSubtitle`) | Thanh thường: tiêu đề 15 Semibold, dòng dưới `caption` Medium màu phụ, cả hai thấp hơn giữa thanh 1,2. Tiêu đề lớn: thanh cao thêm 21,33, dòng dưới là `caption` |
| Menu của tiêu đề (`.toolbarTitleMenu`) | Vòng tròn 17,33 màu nền phụ có `chevron.down` 9 Bold, cách chữ 7,3; menu mở đè lên tiêu đề |
| `.toolbarBackground` cho thanh điều hướng | Thay lớp mờ khi có gì cuộn xuống dưới thanh, không có đường kẻ; `.visible` thì luôn hiện. Phủ cả phía sau tiêu đề lớn, và iOS 27.3 che mất tiêu đề đó; ở đây tiêu đề vẫn hiện. Trên iPhone không có tác dụng với tab bar |
| `.toolbarColorScheme(.dark)` | Chữ trắng và kính tối, chỉ trên thanh |
| Thanh cuộn | Rộng 3, cách mép màn hình 3 (kể cả khi có thanh bên cạnh trang), đen 35%. Chạy từ đáy thanh trên + 3 tới đầu thanh dưới − 3, nhưng dừng trước góc bo của màn hình: 62 trên Pro Max, 59 trên Duo. Dài = đoạn đó × chiều cao màn hình / (nội dung + phần dưới các thanh) |
| Nút trên thanh | Kính cao 44, cách mép 16; nút quay lại là hình tròn 44 chỉ có mũi tên |
| Nội dung cuộn dưới thanh | Chỉ hiện khi tiêu đề lớn đã thu lại, cắt thẳng ở đáy thanh bằng một đường 1 pixel (10% đen, hoặc trắng ở chế độ tối). Màu = 0,5 × nền trang + 0,18 × lớp nhòe nhẹ (bão hòa 1,2) + lớp nhòe rộng (σ 27, bão hòa 1,5) × 0,287 + 0,056; chế độ tối là × 0,204 + 0,03. σ của lớp nhẹ tăng từ 1,1 ở đáy thanh lên 3,8 ở cách đáy 44. Nội dung được soi gương ở đáy thanh, nên phần bên dưới không lọt vào |
| Tab bar | Viên thuốc cao 62, cách đáy và hai bên 21. Tới 3 tab: mỗi tab cách nhau 86, vùng chọn 94 × 54. Từ 4 tab: trải hết bề ngang, vùng chọn phủ lên nhau 13,33 |
| Vùng chọn khi để yên | Sáng: 1,133·c − 0,203; tối: 0,84·c − 0,063, với `c` là màu của thanh |
| Tab bar thu nhỏ | Thu lại sau khi cuộn xuống liên tục 64; chỉ mở ra khi về tới đầu trang hoặc chạm vào icon, không mở khi cuộn ngược giữa chừng. Đổi trang giữ nguyên trạng thái. Nút tròn 48 cách mép và đáy 28, chỉ còn icon. Tab tìm kiếm thành nút tròn riêng bên phải |
| Phụ kiện của tab bar | Viên thuốc cao 48, trên thanh 8; khi thanh thu nhỏ thì nằm giữa hai nút, cách mỗi nút 14 |
| Thanh đáy, ô tìm kiếm | Cao 48, cách mép và đáy 28. Khi có bàn phím: cách mép và bàn phím 8, thêm nút đóng tròn cách 12; thanh điều hướng ẩn đi |
| Lề trang | 16, hoặc 20 khi màn hình rộng từ 414. iPhone Duo: xem bên dưới |
| Mục trong tab bar | Icon 18 Medium cỡ `large`, chung một đường cơ sở, chữ 10 Medium, đang chọn thì Semibold và có màu nhấn |
| Huy hiệu của tab | Viên thuốc đỏ cao 20,33, chữ 13 trắng, đệm ngang 6; bắt đầu trước mép phải của icon 4,5, đỉnh cao hơn icon 4,7 |
| Trang vuốt (`.page`) | Chấm đường kính 7,5 cách nhau 18, tâm cách đáy 25; đang xem trắng, còn lại trắng 40% |
| Sheet lửng | Xếp theo cả bề ngang màn hình `W` rồi thu còn (W − 16) / W, nên cách mép 8. Bo liên tục: trên 38, dưới 54, đồng tâm với màn hình. `.medium` cao 0,56 × phần dưới thanh trạng thái, `.height(h)` là h + vùng an toàn. Kính mờ hoàn toàn. Thanh kéo 57,6 × 3,8 chỉ hiện khi có từ hai mức cao trở lên. Nội dung nằm giữa sheet |
| Sheet lớn | Bắt đầu từ đáy thanh trạng thái, nền đặc, bo trên 38 |
| Alert | Rộng 320, bo 34, chữ căn trái bắt đầu ở 23, các phần cách nhau 18, nút cao 48 cách nhau 8, nền 12,7% đen (tối: 12,6% trắng). Lời nhắn 41,5% đen (tối: 34,5% trắng); nút xóa #EE2D30 (tối #FF686B). Nút hủy nằm bên trái khi có hai nút, dưới cùng khi có nhiều hơn |
| Ô nhập trong alert | Viên thuốc cao 48, ô đầu có con trỏ ngay |
| Lớp tối phía sau | Đen 20%, chế độ tối 48% |
| Menu | Rộng 250, bo 34, đệm trên dưới 10. Hàng cao 42; tâm icon cách trái 40, chữ cách trái 64. Vạch chia cao 21, thụt 24. Che đúng chỗ nút đã mở nó: nút ở nửa dưới màn hình thì menu mở lên trên và đảo thứ tự (trừ menu của `Picker`), thẳng mép trước hoặc mép sau của nút, hoặc ở giữa khi tâm nút cách tâm màn hình dưới 20. Giữa hai nhóm là 21 |
| Popover, hộp xác nhận | Mũi tên rộng 26, cao 13, chạm vào view gốc; không có lớp tối. Hộp xác nhận rộng 240, nút xếp dọc, không hiện nút hủy. Không có tên thì lời nhắn là chữ `body` màu chính, canh giữa |
| Dấu chọn trong menu | Tâm cách trái 27; menu có hàng chọn được thì mọi chữ và icon lùi vào thêm 16 |
| Mục trong menu | Tên cao 28,67, chữ 13 Medium màu phụ |
| `ControlGroup` trong menu | Hàng cao 56,5, icon trên chữ 12 Medium |
| Menu con | Rộng bằng menu cha, tên (Semibold, mũi tên xuống) nằm đúng hàng đã mở nó. Menu cha thu còn 0,97 quanh giữa cạnh trên và mờ 50% |
| Context menu | View được giữ phóng 1,15 lần, menu cách nó 19,5 |

## iPhone Duo

Đo trên simulator iPhone Duo (iOS 27.3). Gập: cửa sổ 466 × 678. Mở: 951 × 669 khi nằm ngang, 669 × 951 khi đứng. UIKit gọi cột bên cạnh là "vertical bar".

| Mục | Số đo |
|---|---|
| Vùng an toàn | Gập, và mở nằm ngang: phải 84, đáy 34, trên 0. Mở đứng: trên 82, đáy 34, như iPhone thường |
| Lề | Trang và danh sách: trước 20, sau 0, tức là tới sát vùng an toàn; trong sheet: trước 16, sau 0 |
| Khoảng trên nhóm đầu và trên đầu mục đầu tiên | 0, không phải 35 và 22 như iPhone thường |
| Size class | Gập: ngang compact, dọc regular. Mở: cả hai regular |
| Nút trên thanh | Chỉ có icon thì xếp dọc trong cột: viên kính rộng 48, cách mép 24, mỗi nút cách nhau 52; hai miếng kính cách nhau 12; bắt đầu ở 124 khi mở, 174 khi gập. Khi gập, nút quay lại cũng ở đó. Nút có chữ ở lại trên thanh của trang, cao 48; cạnh tiêu đề lớn thì nút bên trái chuyển sang bên phải và cuộn đi cùng tiêu đề |
| Tìm kiếm | Là nút tròn trong cột; chạm vào mới mở ô nhập |
| Tab | Viên thuốc rộng 48, cao 50n + 12, chỉ có icon, cách mép và đáy 24; vùng chọn 44 × 58 |
| Tiêu đề lớn | Chữ 28 Bold tại (20, 29), nội dung bắt đầu ở 82; cuộn đi cùng nội dung. Khi mở và có nút quay lại (tại y 24) thì nằm cạnh nút. Có tiêu đề phụ thì chữ `title2` Bold |
| Tiêu đề nhỏ | Nằm ở đầu dòng, tại 20, không ở giữa |
| Sheet | Góc phía bản lề bo 6. Sheet lớn cách mọi mép 8. `.height(200)` bắt đầu ở 436 |
| `NavigationSplitView` | Mở nằm ngang vẫn chỉ hiện cột chi tiết lúc đầu |
| Cửa sổ | Phải tạo bằng `initWithWindowScene:`. Tạo bằng `initWithFrame:` rồi mới gắn scene thì vùng an toàn khi mở là của chiều khác |

## iPad

Đo trên simulator iPad Pro 13" (1032 × 1376, iOS 27.3).

| Mục | Số đo |
|---|---|
| Vùng an toàn | Trên 32, đáy 20 |
| Tab ở trên | Kính cao 46, viền 4, chữ 17 Medium (đang chọn: Semibold, màu nhấn) đệm ngang 15,75; tab tìm kiếm chỉ có icon |
| Thanh bên của tab | Rộng 280, hàng cao 48 |
| Nút trên thanh | Cách mép 10 |
| `NavigationSplitView` hai cột | Cột đầu 320; cửa sổ đứng thì lúc đầu chỉ hiện chi tiết |
| `NavigationSplitView` ba cột | Cột đầu 280, giữa 340 và một vạch; cửa sổ ngang lúc đầu hiện hai cột cuối |
| Cột đầu che lên trên | Khi phần còn lại hẹp hơn 450; phía sau tối 20%, chạm vào thì đóng |
| Sheet | 580 × 660 ở giữa; bên trong có size class ngang compact |
| Hộp xác nhận | Rộng 288 |
| Menu | Rộng 224, bo 24, hàng 38, chữ Subheadline; nút ở nửa dưới màn hình thì menu mở lên trên |

## Cuộn, giữ và căn chỉnh

| Mục | Số đo |
|---|---|
| Thanh trên bàn phím (`.keyboard`) | Cao 48, sát trên bàn phím, cách hai bên 20; kính như thanh công cụ |
| Giữ nút lặp, `Stepper` | 5 lần cách nhau 0,5 giây, 15 lần cách nhau 0,1 giây, sau đó 0,05 giây. Nhả tay không chạy thêm |
| `.buttonBorderShape(.roundedRectangle)` | Bo 6, 7, 10 cho cỡ nhỏ, thường, lớn |
| `.buttonBorderShape(.circle)` | Đường kính 25,5, 31, 47 |
| `@ScaledMetric` | Theo tỉ lệ chiều cao dòng của kiểu chữ, làm tròn tới pixel |
| `pinnedViews` | Đầu mục dừng cách chân mục đúng một khoảng `spacing`, rồi bị đẩy đi. Chân mục nằm ở đáy vùng an toàn |
| Cuộn hai chiều | Kéo chéo được; nội dung nhỏ nằm ở góc trên bên trái |
| `alignmentGuide` | Căn chỉnh tùy chỉnh đi xuyên stack con, lấy trung bình các view bên trong; `.leading`, `.top` thì không |
| `.defaultFocus` | Không có tác dụng trên iPhone và iPad |
| Tiếng Anh ở Việt Nam | `15 Nov 2023`, `15/11/2023, 05:13`, `12.345,6` |

## Mép, lớp và ô giữ chỗ

Đo trên iPhone Duo (iOS 27.3, gập: 466 × 678, vùng an toàn bên phải 84, đáy 34).

| Mục | Số đo |
|---|---|
| `Color`, gradient là một view | Dừng ở vùng an toàn. `.background(màu)` thì tràn ra mép, `.background { Color.red }` thì không |
| `.safeAreaPadding` | Mặc định 16. View thường to thêm đúng bằng phần đệm, như `.padding`; nội dung cuộn và `.ignoresSafeArea()` dùng được phần đệm đó |
| `.safeAreaInset` | View to bằng nội dung + 8 + thanh, không giãn hết chỗ. Thanh ở cạnh trái, phải được đề nghị hết chiều cao |
| `ScrollView` ngang | Nội dung đi tiếp tới mép màn hình, qua cả vùng an toàn; trong một `ScrollView` dọc cũng vậy |
| `.zIndex` | Chỉ so với các view cùng chứa; đi qua modifier và thân của view tự viết, không đi qua stack |
| `ScrollGeometry` | `contentOffset` khi đứng yên = −(thanh + lề). `contentSize` và `containerSize` không tính lề. `visibleRect` tính cả phần dưới thanh |
| `onScrollPhaseChange` | `idle → interacting → decelerating → idle`; code cuộn: `idle → animating → idle`. Chỉ chạm thì không báo. Vận tốc tính bằng điểm trên mili giây |
| Chữ khi `.redacted(.placeholder)` | Mỗi dòng một thanh từ đường cơ sở lên tới đỉnh chữ hoa (0,705 × cỡ), bo 0,2 × chiều cao, 16% màu chữ |
| Bề rộng thanh đó | Mọi ký tự, kể cả dấu cách và xuống dòng, rộng như nhau: 7,9 ở cỡ 17, 14,07 ở cỡ 28, 17 ở cỡ 34; không đổi theo độ đậm. Ngắt dòng ở bất cứ đâu, dòng đầy thì thanh dài hết dòng |
| Hình khi `.redacted(.placeholder)` | Icon thành ô vuông cạnh bằng cỡ chữ, ảnh thành khung của nó, 16%. Hình vẽ và màu giữ nguyên, nút vẫn bấm được |
| `.privacySensitive()` | Chỉ ẩn khi lý do là `.privacy`; với `.placeholder` thì vẫn hiện |
| Gradient trên chữ | Trải hết phần chữ có gradient đó, qua mọi dòng, cả gạch chân; mỗi icon và hình một lần riêng. Emoji giữ màu |
| Pha màu trong gradient | Trong không gian Oklab: giữa (255, 56, 60) và (0, 136, 255) là (171, 120, 168) |
| `Color.gradient` | Từ trên xuống: (47, 169, 255) → (0, 136, 255), (255, 99, 102) → (255, 56, 60), đen (50, 50, 50) → đen; trắng thì tối đi, còn (229, 229, 229) |
| `.foregroundStyle` quanh nút | Thắng màu nhấn ở mọi kiểu nút, `Link` và `Menu`, cả nút xóa. Nút `.bordered` đang tắt: 75% |
| `.presentationBackground` | Phủ lên kính của sheet, trong góc bo. Sheet kính vẫn là kính ở chỗ trong suốt |
| `.keyboardShortcut` | Nút đầu tiên trùng phím được chọn. Nút đang tắt hoặc `.hidden()` thì không, `.opacity(0)` thì có. Khi sheet mở, phím của trang phía sau không chạy. Tên nút `.defaultAction` đậm hơn |

`.hoverEffect` chưa đo được: simulator iPhone Duo và 18 Pro Max trả lời `supportsPointerInteraction` là không. Hành vi theo tài liệu của Apple: `.automatic` nâng view có nền đặc, và tô sáng view trong suốt; màu và cỡ là tự chọn.

## Danh sách

| Thành phần | Số đo |
|---|---|
| Khoảng cách giữa hai nhóm | 35; 17,33 khi giữa chúng có chân mục hoặc đầu mục, và 0 khi có cả hai |
| `.listSectionSpacing(.compact)` | 12, và 6 cạnh đầu mục hoặc chân mục; kiểu `plain` không đổi. Số tự chọn thì thêm đúng số đó trong mọi trường hợp. Đặt trên một `Section` thì tính cho cả hai phía |
| `.listRowSpacing(10)` | Chỉ giữa các hàng cùng nhóm. Kiểu có thẻ: mỗi hàng một thẻ bo 26, không còn đường kẻ. `grouped`: hàng nào cũng có đường trên suốt bề ngang. `plain`: giữ đường kẻ |
| `.scrollContentBackground(.hidden)` | Kiểu `plain`: hàng vẫn có nền trắng tới hai mép, chỉ chỗ trống và đầu mục cho thấy nền phía sau |
| Nhóm | Cách hai bên bằng lề trang, bo liên tục 26 |
| Hàng | Cao ít nhất 54, đệm dọc 15, đệm ngang 20. Hàng có `Slider`: 61, có hay không có nhãn, trên cả Duo lẫn Pro Max |
| `Picker` kiểu `.inline` | Là một nhóm riêng, tên của nó thành đầu mục |
| Đường kẻ | Dày 1, bắt đầu từ chữ ngoài cùng bên trái của hàng, kết thúc cách mép 20 |
| Đầu mục | Cao 42,33, chữ 17 Semibold màu phụ, không viết hoa |
| Chân mục | Chữ 13 màu phụ, cách nhóm 9, dưới nó còn 16 |
| Icon của `Label` | Màu nhấn, trong cột rộng 24, chữ cách trái 40 |

Các số còn lại đo trên iPhone 18 Pro Max (440 × 956).

| Thành phần | Số đo |
|---|---|
| Kiểu `grouped` | Hàng rộng hết màn hình, không bo; thêm đường kẻ dày 1 ở đầu và cuối nhóm |
| Kiểu `plain` | Không có nền riêng, hàng cuối cũng có đường kẻ. Đầu mục cách nhóm trước 22, và cách đỉnh 22 nếu không có tiêu đề lớn. Chân mục trông như một hàng |
| Đầu mục dính | Nằm ngay dưới thanh điều hướng, vùng mờ của thanh kéo xuống hết đầu mục. Đầu mục sau đẩy nó đi |
| Kéo để làm mới | Vòng xoay rộng 29, tâm dưới thanh 30, đứng yên. Tám cánh hiện dần khi kéo từ 26 tới 190; tới 190 là chạy ngay, chưa cần nhấc tay. Trong lúc chạy nội dung lùi xuống 60 |
| Hàng đang vuốt | Nền #E5E5EA (tối #2C2C2E), bo đầu tối đa 27, nền trang hiện ra phía sau. Không còn đường kẻ ở trên lẫn ở dưới |
| Nút khi vuốt, hàng thấp | Viên thuốc cao kém hàng 8, cách nhau và cách mép 10, chữ 13 trắng bên cạnh icon, rộng bằng nút rộng nhất |
| Nút khi vuốt, hàng từ khoảng 70 | Chỉ còn icon trên viên thuốc 60 × (cao hàng − 30), chữ 11 màu phụ ở dưới. Hàng rất cao: hình tròn 50 |
| Chế độ sửa | Nút xóa và dấu chọn đường kính 22, tâm cách mép nhóm 32 và 72; mỗi thứ đẩy nội dung vào 40. Tay nắm rộng 22, cách phải 21. Nút "Sửa" thành nút tròn màu nhấn có dấu tích |
| Hàng được chọn | Nền #D1D1D6 (tối #3A3A3C) |
| Hàng đang được dời | Góc vuông, phóng 1,028, hơi trong, có bóng. Nhóm bo góc theo thứ tự mới, chỗ trống để lộ nền trang |

## Điều khiển

| Thành phần | Số đo |
|---|---|
| Toggle | 63 × 28, núm 37 × 24 cách viền 2 |
| Slider | Cao 31, rãnh 6, núm 37 × 24 |
| Stepper | 93 × 32, viên thuốc; vạch giữa cao 24, dấu 16 Semibold, nền tối 15% |
| Picker phân đoạn | Chiếm 31, vẽ cao 32, vùng chọn cách viền 2 (tối #5A5A5F), chữ 13. `.large` và `.extraLarge`: chiếm 48, vẽ cao 49, chữ vẫn 13; `.small` và `.mini` như thường. Rộng tự nhiên: mỗi ô là nhãn rộng nhất + 20 |
| Thanh tiến trình | Cao 4, cách nhãn 4 |
| Vòng xoay | 20, nhỏ 14, lớn 37; nhãn cách 8 |
| Bóng của núm | Slider: σ 4,5, lệch 1,15, đen 12,5%. Toggle: không có |
| Đang tắt | Slider và toggle mờ 50% |
| Picker trong hàng | Giá trị màu phụ, mũi tên đôi 13; menu mở từ trên chữ 8 và thẳng mép phải với hàng |
| Bánh xe | Cao 216, hàng cách nhau 32 trên mặt trụ bán kính 86 (mỗi hàng 0,3726 rad), chữ 21. Dải giữa cao 34, thụt 9, chữ 23,5. Đó là bánh xe của `DatePicker`, rộng 320 (xem bảng dưới). Của `Picker`: hàng 31, chữ 20, dải giữa cao 32, không phóng to; dải màu đen 4,3% |
| `DatePicker` thu gọn | Viên thuốc cao 36,33 (38 khi có cả ngày và giờ), đệm ngang 12, cách nhau 4; mở ra thì chữ thành màu nhấn. Khung lịch 320 × 334, khung giờ 232 × 205, cách viên thuốc 9, không có mũi tên |
| Lịch | Ngày chữ 20, ô vuông rộng 1/7 (trong khung nổi cao 45,67); tâm tiêu đề cách đỉnh 35, tên thứ (13 Semibold, viết hoa) 78,5, tuần đầu bắt đầu từ 88,3 |
| Ngày trong lịch | Đang chọn: tròn 44 màu chữ, số Semibold màu nền. Hôm nay: số màu nhấn trên tròn màu nhấn 13%, được chọn thì tròn màu nhấn và số trắng |
| `Gauge` | Thanh cao 16; `accessoryLinear` cao 8, giá trị thay cho nhãn đầu; `accessoryLinearCapacity` trông như thanh tiến trình. Vòng tròn 58, nét 5,5; vòng hở chừa 90° ở đáy, chấm có khoảng trống bao quanh |
| `GroupBox` | Bo 8, đệm 16, tiêu đề Semibold cách nội dung 2 |
| `ControlGroup` | Viên thuốc cao 32, các nút rộng bằng nhau |
| Nút nhỏ, thường, lớn | Dòng chữ + 10, 14, 30; đệm ngang 10, 12, 20. Nút chỉ có icon cao 34,67. Nền `.bordered` là `secondarySystemFill`, chữ khi tắt là 75% màu thứ ba |
| Nút bật tắt (`.toggleStyle(.button)`) | Bật: nền màu nhấn 18%. Tắt: không có nền |
| `TextField` | `.roundedBorder` cao 34, viền 1 pixel 20%, bo 5, chữ thụt 7. Ô nhiều dòng: 24 mỗi dòng + 7 |

**Bánh xe của `DatePicker`.** Các cột cách nhau 5, cả nhóm nằm giữa 320:

| Cột | Rộng | Chữ |
|---|---|---|
| Ngày (chỉ có ngày) | 49 | Từ 0 tới 29, sát phải |
| Tháng | 133 | Bắt đầu ở 9, hoặc ở 0 nếu là cột đầu |
| Năm | 75 | Ở giữa |
| Ngày (kèm giờ) | 133 | Kết thúc ở 125. Không có dấu phẩy sau thứ |
| Giờ | 59; 12 giờ: 55; kèm ngày: 49; kèm ngày và 12 giờ: 45 | Từ 0 tới 29, sát phải |
| Phút | 50 | Ở giữa |
| Sáng, chiều | 65; kèm ngày: 51 | Ở giữa |

- Ngày, tháng, giờ và phút đi vòng; năm, ngày kèm giờ và sáng chiều thì không. Quay tháng qua tháng 12 không đổi năm. Quay giờ từ 11 sang 12 đổi sáng thành chiều và ngược lại, nhưng không đổi ngày.
- Tháng nào cũng có 31 ngày. Ngày không có thật và những gì ngoài giới hạn chỉ còn 23% độ đậm, kể cả ở dải giữa. Dừng ở đó thì bánh xe tự quay về: ngày 30/2 về 28/2, ngoài giới hạn về chính giới hạn.
- Nhãn nằm bên trái, ngang giữa bánh xe, còn bánh xe luôn rộng 320 và sát phải; nhãn dài thì xuống dòng. Trong `Form` và `List` nhãn nằm trên, cách 4, bánh xe sát trái.

**`SecureField`.** Chấm đường kính 0,43 cỡ chữ, cách nhau 0,61 cỡ chữ (chữ 17: 7,33 và 10,33). Chấm đầu cách mép ô 1,73, tâm ở giữa ô. Phím tìm trên bàn phím bị tắt khi ô tìm kiếm còn trống.

**`Label` có icon là view.** Cách chữ 8. Trong danh sách, icon nằm giữa cột rộng 24 và không làm hàng cao thêm.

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

## Văn bản

Đo trên iPhone Duo (iOS 27.3).

| Kiểu chữ (cỡ chữ `large`) | Một dòng cao | Mỗi dòng sau thêm |
|---|---|---|
| `largeTitle` | 42,67 | 43 |
| `title` | 37,67 | 38 |
| `title2` | 28,33 | 30 |
| `title3` | 26 | 27 |
| `body`, `headline` | 22,33 | 24 |
| `callout` | 21,33 | 23 |
| `subheadline` | 20 | 22 |
| `footnote` | 17,67 | 20 |
| `caption` | 16,33 | 18 |
| `caption2` | 15,33 | 15 |

Số cho cả 12 cỡ chữ ở [type_metrics.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/type_metrics.rs), lấy bằng cách hỏi SwiftUI kích thước của `Text`. Font `.system(size:)`: cao 1,1934 × cỡ, đường cơ sở ở 0,952 × cỡ.

| Khoảng cách mặc định của `VStack` | Số đo |
|---|---|
| Chữ, rồi chữ | 2 giữa hai dòng `body`; 0,67 phía trên `title` |
| View khác, rồi chữ | 8; 13,33 trên `title`, 5,67 trên `caption` |
| Chữ, rồi view khác | 12,67; 22 dưới `title`, 9,67 dưới `caption` |
| Hai view khác, và mọi `HStack` | 8 |
| `Grid` | Như trên, theo từng hàng |

Icon có khung, vùng vẽ và đường cơ sở như SF Symbols: [symbol_metrics.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/symbol_metrics.rs) chỉ có kích thước ở cỡ 100, đo bằng cách vẽ ra ảnh; hình vẽ là của RustUI. `.imageScale`: nhỏ 0,79, lớn 1,28 lần.

| Mục | Số đo |
|---|---|
| `.lineSpacing` | Chiều cao = n × dòng + (n − 1) × khoảng cách; không thêm gì trên dòng đầu và dưới dòng cuối |
| `.kerning`, `.tracking` | Cộng sau mọi ký tự, kể cả ký tự cuối |
| `.baselineOffset(±10)` | Dòng cao thêm 10 |
| Kiểu serif, rounded, monospaced | Chiều cao dòng như font thường |
| Font tùy chỉnh | Dòng cao theo font (Pacifico 17 → 30); lớn theo tỉ lệ chiều cao dòng của kiểu chữ trong `relativeTo:` |
| Gạch chân | Cách đường cơ sở 0,12 × cỡ, dày cỡ / 17 (ít nhất 1), chừa chỗ cho nét móc xuống |
| Gạch ngang | Tâm cao hơn đường cơ sở 0,255 × cỡ |
| Kiểu nét (đơn vị là độ dày) | `dot` 3-3 · `dash` 10-5 · `dashDot` 10-3-3-3 · `dashDotDot` 10-3-3-3-3-3 |
| Link | Màu nhấn, không gạch chân; URL, email và `www.` viết trần cũng thành link |
| Markdown | Chỉ có kiểu trong dòng; `#`, `-` và `1.` hiện nguyên |
| `.textSelection` | Nhấn giữ thì chọn một từ, có tay cầm và menu |
| `TextField(value:format:)` | Giá trị đổi ở mỗi phím đọc được, bỏ qua phần thừa phía sau; chữ và giá trị chỉnh gọn khi rời ô (9,505 → 9,5) |
| Tiền | Làm tròn nửa về số chẵn (12,345 → 12,34) |

## Tìm kiếm và nhóm mở được

| Mục | Số đo |
|---|---|
| Gợi ý | Thay cho trang bằng danh sách phẳng, hàng màu nhấn; chọn xong thì ẩn tới khi chữ đổi |
| Phạm vi tìm | Thanh kính cao 36, ô chọn màu xám; hiện khi gõ ký tự đầu, hoặc ngay lập tức với `.onSearchPresentation` |
| Nút xóa chữ | `xmark.circle.fill` màu đen |
| `DisclosureGroup` trong danh sách | Hàng 54, mũi tên 10,3 × 14 semibold màu chữ, thụt 20 mỗi cấp |
| `DisclosureGroup` bên ngoài | Tiêu đề cao 30,3 màu nhấn, nội dung ngay bên dưới, canh giữa |
| `Section(isExpanded:)` | Kiểu `insetGrouped` không có mũi tên |

## Biểu đồ

| Mục | Số đo |
|---|---|
| Lưới | 0,5 pt, #C6C6C8 (tối #38383A); vạch dọc nét đứt 2-2, kéo qua khỏi nhãn |
| Nhãn trục | `caption2`, màu phụ. Trục y ở bên phải, cách 4. Số trên trục x nằm bên phải vạch, bỏ số cuối |
| Bước chia | Nhiều nhất 5 bước, là 1, 2 hoặc 5 × lũy thừa của 10 |
| Cột | Rộng 70% phần của nó, bo 2 ở đầu tự do; đặt cạnh nhau thì 70% của mỗi nửa |
| Đường, điểm | Đường dày 2; điểm đường kính 8; ký hiệu trên đường là vòng rỗng |
| Chú giải | Chấm 8, cách chữ 5, cách nhau 8 |
| Thứ tự màu | Xanh dương, xanh lá, cam, tím, đỏ, lục lam, vàng |
| Cột ngang | Tên nằm trong biểu đồ, góc trên bên trái. iOS 27.3 vẽ tên đè lên vạch lưới; ở đây đặt dưới vạch |
| Chọn | Bắt đầu sau khi giữ một chút hoặc kéo ngang; nhấc tay thì về `nil` |

## Trợ năng

Đo trên iPhone Duo (466 × 678 khi gập), iOS 27.3.

| Cài đặt | Giao diện |
|---|---|
| Cỡ chữ, trên các thanh | Dừng ở `xxxLarge`: tiêu đề, nút trên thanh, tab bar. Picker phân đoạn, lịch và bánh xe không đổi |
| Cỡ chữ, trong danh sách | Hàng và đầu mục cao theo chữ, đệm giữ nguyên. Từ `accessibility1`, nhãn và giá trị xếp dọc cách nhau 8, trừ `Toggle` và `Stepper` |
| `DatePicker` thu gọn ở cỡ trợ năng | Viên thuốc cao bằng dòng chữ + 16; ngày và giờ xếp dọc, thẳng mép sau |
| Chế độ sửa ở cỡ trợ năng | Nút xóa và dấu chọn to dần tới 1,5 lần, nội dung lùi vào 55 |
| Menu và alert ở cỡ trợ năng | Menu rộng tới 350, chữ hai dòng, cuộn khi cao hơn màn hình. Alert rộng tới 370, mỗi nút một dòng |
| Chữ đậm | Nét dày thêm 200, riêng nét mảnh thêm 100 |
| Tăng tương phản | Bảng màu hệ thống đậm hơn; kính có viền |
| Giảm trong suốt | Kính thành màu trắng, hoặc rgb(20, 20, 21) khi tối, có viền mảnh. Thanh điều hướng đặc, kẻ một đường ở đáy |
| Giảm chuyển động | Menu và popover hiện dần tại chỗ thay vì chảy ra từ nút; kính không co giãn. Chuyển trang và sheet vẫn trượt |
| Phải sang trái | `offset`, `position`, góc xoay, gradient và hình tự vẽ đều lật. Hình tròn, viên thuốc, icon không có hướng (kể cả `chevron.right`) thì không |

## Màu nhấn phía sau sheet, alert và popover

Chỉ phần **tô màu** chuyển sang xám; chữ màu nhấn giữ nguyên. Menu không làm xám. Nếu app đặt `.tint(..)` thì chỉ `Slider` đổi màu.

| Thành phần | Sáng | Tối |
|---|---|---|
| Nút nổi (`borderedProminent`), thanh tiến trình | #A0A0A0 | #727272 |
| Nút kính nổi (`glassProminent`) | #BDBDBD | #616161 |
| Slider, với `L` là độ sáng của màu (0 đến 1, đã mã hóa sRGB) | 0,18 + 0,8·L | 0,02 + 0,8·L |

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

## Chuyển động

Đo trên iPhone 18 Pro Max: đường cong lấy từ giá trị mà SwiftUI đưa cho một view `Animatable` ở từng khung hình, phần còn lại từ quay màn hình.

| Mục | Số đo |
|---|---|
| Lò xo có sẵn (chu kỳ, độ tắt) | Mặc định, `.spring` và `.smooth`: 0,5 và 1. `.snappy`: 0,5 và 0,85. `.bouncy`: 0,5 và 0,7. `.interactiveSpring`: 0,15 và 0,85 |
| Đổi hướng giữa chừng | Lò xo đi tiếp với vận tốc đang có. Đường cong khác thì xuất phát từ giá trị vẫn đang chạy của animation cũ |
| `completion:` | Gọi sau đúng một chu kỳ của lò xo, dù nó còn rung; gọi ngay nếu không có gì đổi |
| Chuyển trang | Lò xo 0,3 không nảy; trang dưới lùi 30%, tối thêm 10%. Trang đang chạy bo góc 62 như màn hình. Vuốt quay lại được từ bất cứ đâu |
| Thanh điều hướng khi chuyển trang | Kính đứng yên và đổi hình, giữa chừng phồng thêm 4 mỗi phía. Nút cũ nhòe đi trước, nút mới rõ dần sau; tiêu đề trượt theo trang. Khi ngón tay còn kéo thì nút chưa đổi |
| Trang mở ra từ thẻ (`.zoom`) | Vào: lò xo 0,35 không nảy; ra: 0,32 và 0,92. Trang thu theo bề ngang, canh đỉnh, cắt theo khung. Trang dưới thu còn 0,92 và tối thêm 15% |
| Kéo trang đó xuống | Trang nằm dưới ngón tay, nhỏ đi 0,64 × (quãng kéo / chiều cao màn hình) |
| `.numericText` | Mỗi chữ số sau bắt đầu trễ 0,1 giây, lăn khoảng 0,42 cỡ chữ và nhòe; không theo thời lượng của `withAnimation` |
| Chữ thường khi đổi trong animation | Chữ cũ mờ dần thành chữ mới |
| `.scrollTransition` | Theo phần nhìn thấy của view trong vùng an toàn, qua đường cong `easeInOut` |
| Transition | `.scale` thu về 0 và không mờ. `.slide` vào từ đầu dòng, ra ở cuối dòng. View mới hiện đúng chỗ của nó dù khung chứa còn đang chạy |

## Cử chỉ

| Mục | Số đo |
|---|---|
| Chạm | Chờ 0,35 giây nếu bên trong còn có thể có lần chạm thứ hai |
| Kéo để cuộn | 10 pt đầu không cuộn: ngón tay đi 30 thì trang đi 20 |
| Kéo trong `ScrollView` | `.gesture`, `.highPriorityGesture` và cả `.simultaneousGesture` trên view con đều giữ ngón tay lại, trang không cuộn. "Simultaneous" chỉ có nghĩa với cử chỉ của nội dung bên trong |
| `translation` lần đầu | Tính từ chỗ chạm, không trừ 10 pt đầu |
| Nhấn giữ rồi kéo | `.first(true)` ngay khi chạm, `.second(true, nil)` khi đủ giờ |
| Kéo thả | Giữ 0,5 giây; view phóng 1,12 và có bóng, khi rời chỗ còn 1,07 và trong 80%. View gốc vẫn ở chỗ cũ. Thả trúng thì thu còn 0,65 và mờ đi |

## View gốc trong SwiftUI

Đo bằng `UIViewRepresentable` trên iOS 27.3, theo từng chiều:

| Trường hợp | Kích thước |
|---|---|
| Không có kích thước riêng (`noIntrinsicMetric`) | Nhận hết phần được đề nghị; `fixedSize()` thì bằng 0 |
| Ưu tiên ôm nội dung (hugging) từ 750 | Không lớn hơn kích thước riêng |
| Ưu tiên ôm nội dung dưới 750, như `UILabel` (251) | Giãn hết phần được đề nghị |
| Ưu tiên chống nén (compression resistance) từ 750, như `UILabel` | Không nhỏ hơn kích thước riêng, tràn ra ngoài nếu thiếu chỗ |
| Ưu tiên chống nén dưới 750 | Thu lại vừa phần được đề nghị |

## Hiệu ứng

| Mục | Số đo |
|---|---|
| `.blur(radius:)`, `.shadow(radius:)` | Bán kính chính là σ |
| `.shadow` trên view có nhiều lớp | Mỗi thứ được vẽ có bóng riêng, nên chữ đổ bóng lên nền của chính nó; `.compositingGroup()` gộp lại thành một |
| `.saturation`, `.grayscale` | Độ sáng 0,2126 / 0,7152 / 0,0722 |
| `.hueRotation` | Ma trận của SVG và CSS |
| `rotation3DEffect` | Mắt cách view (cạnh dài nhất của view / `perspective`) |
| Vật liệu | Nhòe σ ≈ 23. Màu = độ sáng tra theo bảng dưới + chroma × hệ số |
| Mép mềm khi cuộn | Bắt đầu trước thanh 24, đậm đều dần tới gần hết sau 80 (trên) hoặc 108 (dưới). Mép tự động: cứng ở trên, không có ở dưới |
| Góc bo liên tục | Đường cong của Apple, bắt đầu cách góc 1,528665 lần bán kính. Kính dùng đường lũy thừa gần nhất với nó, lệch tối đa 0,3% bán kính |

Độ sáng sau vật liệu, khi nền có độ sáng 0, ¼, ½, ¾ và 1:

| Vật liệu | Sáng | Hệ số | Tối | Hệ số |
|---|---|---|---|---|
| `ultraThin` | 0,345 · 0,51 · 0,667 · 0,82 · 0,96 | 0,55 | 0,121 · 0,25 · 0,391 · 0,536 · 0,693 | 0,545 |
| `thin` | 0,555 · 0,684 · 0,786 · 0,873 · 0,959 | 0,544 | 0,12 · 0,214 · 0,296 · 0,382 · 0,488 | 0,535 |
| `regular` | 0,775 · 0,818 · 0,88 · 0,935 · 0,963 | 0,38 | 0,122 · 0,208 · 0,251 · 0,278 · 0,325 | 0,38 |
| `thick`, `ultraThick` | 0,915 · 0,926 · 0,95 · 0,966 · 0,962 | 0,18 | 0,122 · 0,154 · 0,166 · 0,162 · 0,146 | 0,184 |
| `bar` | 0,701 · 0,826 · 0,94 · 1 · 0,972 | 0,28 | 0,075 · 0,234 · 0,293 · 0,313 · 0,344 | 0,505 |

## Hiệu ứng của icon

Đo từ video 60 hình mỗi giây, `circle.fill` và `minus` cỡ 120.

| `.symbolEffect` | Số đo |
|---|---|
| `.bounce` | Dài 0,68 giây. To tới 1,25 lần ở 0,19 giây, nhỏ lại 0,91 ở 0,41 giây rồi về 1. `.bounce.down` ngược lại: 0,75 rồi 1,11 |
| `.pulse` | Độ đậm 0,65 + 0,35·cos(πt): từ 1 xuống 0,3 rồi về 1 trong 2 giây |
| `.rotate` với `value:` | Một vòng 2 giây, đường cong (0,25; 0,25; 0,25; 1) |
| `.rotate` với `isActive:` | Vòng đầu 2,5 giây, đường cong (0,34; 0,01; 0,88; 0,83), sau đó đều 180° mỗi giây |
| Khi tắt | `.pulse` chạy nốt chu kỳ. `.rotate` quay nốt vòng đang dở, rồi thêm một vòng 2,5 giây chậm dần, là vòng đầu đảo ngược |
| Giá trị đổi khi đang chạy | Lần sau đợi lần trước xong rồi mới chạy |

## Kính

Y là độ sáng của nền phía sau (0 đến 1), chroma là phần màu còn lại sau khi trừ Y.

| Loại | Màu sau khi qua kính |
|---|---|
| Thường, sáng | 0,5235 + 0,505·Y − 0,035·Y² + 0,93·chroma; miếng lớn thêm (0,01 + 0,07·Y·(1 − Y))·a |
| Thường, tối | 0,126 + Y − 0,4·Y² + (1,3 − 0,4·Y)·chroma; miếng lớn nhân 1 − 0,3·Y·b, sheet nhân 1 − 0,19·Y |
| Trong (`clear`) | 0,126 + 0,95·Y + 1,06·chroma |
| Nhuộm màu, sáng | màu nhuộm × (0,81 + 0,19·Y) |

- **Miếng lớn:** với `h` là nửa chiều cao, `a` đi từ 0 ở h = 31 tới 1 ở h = 75, `b` từ 0 ở h = 36 tới 1 ở h = 52. Đo trên các miếng cao 31 tới 200 với năm mức xám. Alert, menu và popover cũng vậy; sheet thì không.
- **Hàng trên sheet kính:** tối hơn sheet đúng 15/255 khi sáng, sáng hơn đúng 15/255 khi tối, dù nền phía sau là gì.
- **Mờ:** hình mờ σ ≈ 12, cộng 54% phần nét **sáng hơn** nó (kính sáng) hoặc 50% phần nét **tối hơn** nó (kính tối). Phần nét giữ nguyên độ sắc. Miếng cao từ 120 trở lên có phần nét mờ hơn (σ ≈ 3,5). Sheet và alert không còn phần nét.
- **Khúc xạ:** hình bị kéo vào trong ở viền, `A·(1 − d/w)^2,4` với `d` là khoảng cách tới viền, `A` bằng nửa chiều cao (tối đa 50), `w` bằng 0,65 nửa chiều cao (tối đa 19).
- **Viền:** sáng ở mép trên và dưới, đường tối mảnh ở hai bên.
- **Bóng:** ở mép dưới, từ 1,2% (miếng cao 62) tới 8% (miếng cao 200).
- **Hòa vào nhau:** smooth-min bậc hai với k ≈ 0,8 × `spacing`.

Mã tương ứng: [glass.wgsl](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-render/src/glass.wgsl) cho màu và khúc xạ, [glass.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/views/glass.rs) cho hành vi, [style.rs](https://github.com/ChillCrabLtd/rust-ui/blob/main/crates/rustui-core/src/style.rs) cho bảng màu.
