# Lộ trình RustUI

Danh sách việc cần làm để RustUI thành một framework hoàn chỉnh, viết app thật và đưa lên store được.

**Cách dùng**

- Các mốc xếp theo thứ tự nên làm. Trong một mốc, việc ở trên quan trọng hơn.
- Mỗi việc có mã riêng (ví dụ `1.3`) để nhắc tới trong commit hoặc khi giao việc. Không đánh số lại; việc mới thêm vào cuối nhóm.
- `[ ]` chưa làm, `[~]` có một phần, `[x]` xong.
- Chỉ đánh `[x]` khi có test, đã chạy trên cả iOS và Android, showcase có ví dụ (nếu là thứ người dùng nhìn thấy) và README đã cập nhật.

| Mốc | Mục tiêu |
|---|---|
| [0](#0-nền-tảng-đã-có) | Nền tảng đã có (v0.1) |
| [1](#1-chạy-tốt-trên-máy-thật) | Chạy tốt trên máy thật |
| [2](#2-nhập-liệu-và-văn-bản) | Gõ được mọi ngôn ngữ, soạn thảo như app gốc |
| [3](#3-state-và-hiệu-năng) | Màn hình lớn, dữ liệu nhiều vẫn mượt |
| [4](#4-trợ-năng-và-bản-địa-hóa) | Ai cũng dùng được, ở mọi ngôn ngữ |
| [5](#5-đủ-bộ-thành-phần-giao-diện) | Đủ thành phần để làm phần lớn app |
| [6](#6-cử-chỉ-animation-và-đồ-họa) | Cảm giác và hình ảnh ngang iOS |
| [7](#7-kết-nối-với-hệ-điều-hành) | Dùng được tính năng của điện thoại |
| [8](#8-công-cụ-cho-lập-trình-viên) | Viết app nhanh, dễ sửa lỗi |
| [9](#9-chất-lượng-tài-liệu-và-phát-hành) | Bản 1.0 |

## Cần quyết định trước

Những lựa chọn này ảnh hưởng tới nhiều việc bên dưới, đổi về sau sẽ tốn công.

- [x] **Q1. Thư viện có được chứa mã Java, Kotlin, Swift hay Objective-C không?** Đã chốt: được, trên cả Android và iOS, miễn là nằm gọn trong thư viện. Người viết app chỉ viết Rust, không thấy, không sửa và không phải cài thêm công cụ cho phần này.
- [x] **Q2. Vẽ bằng GPU theo hướng nào?** Đã chốt: chỉ vẽ bằng GPU, Metal trên iOS và Vulkan trên Android, qua `vello_gpu` và `wgpu`. OpenGL ES là dự phòng trên Android.
- [x] **Q3. Theo giao diện iOS nào?** Đã chốt: Liquid Glass của iOS 26 và 27. Số đo nằm ở [docs/src/ios-27-metrics.md](docs/src/ios-27-metrics.md).
- [x] **Q4. "Rune" trong yêu cầu ban đầu là gì?** Là framework UI [anomalyco/rune](https://github.com/anomalyco/rune), không phải ngôn ngữ script Rune. Những gì nên học từ nó được ghi ở từng việc bên dưới, sau chữ "Rune:". Giấy phép của nó là MIT: học ý tưởng thì tự do, còn chép mã thì phải giữ thông báo bản quyền.

## 0. Nền tảng đã có

- [x] **0.1** Cú pháp SwiftUI: `#[view]`, `ui!`, `#[state]`, `#[binding]`, `#[environment]`, `$x`, nội suy chuỗi, `if`/`for`
- [x] **0.2** Danh tính view theo cấu trúc và theo khóa `ForEach`; state tồn tại đúng vòng đời view
- [x] **0.3** Layout: stack, `Spacer`, `frame`, `padding`, `overlay`, `background`, `aspectRatio`, `layoutPriority`, `GeometryReader`, vùng an toàn
- [x] **0.4** Điều khiển: `Button`, `Toggle`, `Slider`, `Stepper`, `Picker` (segmented, inline), `ProgressView`, `TextField`, `SecureField`
- [x] **0.5** Khung màn hình: `NavigationStack` với tiêu đề lớn và vuốt để quay lại, `TabView`, `List`/`Form`/`Section`, sheet, alert
- [x] **0.6** Cuộn với quán tính và độ nảy kiểu iOS, `LazyVStack`
- [x] **0.7** Animation: lò xo, đường cong, `withAnimation`, `.animation(_:value:)`, transition
- [x] **0.8** Cử chỉ: chạm, chạm đúp, nhấn giữ, kéo
- [x] **0.9** Vẽ: hình cơ bản, `Path`, `trim`, gradient tuyến tính, bóng, cắt hình, ảnh PNG/JPEG, 60 icon
- [x] **0.10** Sáng/tối theo hệ thống hoặc do app chọn, kể cả bàn phím iOS và icon thanh trạng thái
- [x] **0.11** Chạy trên iOS simulator và Android emulator; `cargo rustui ios|android` không cần Xcode project hay Gradle
- [x] **0.12** Test hành vi không cần cửa sổ, xuất ảnh PNG bằng `Snapshot`

## 1. Chạy tốt trên máy thật

- [ ] **1.1** Ký và cài app lên iPhone: `cargo rustui ios --device` cho máy thật, chọn team và provisioning profile
- [ ] **1.2** Chạy showcase trên ít nhất một iPhone và hai máy Android (một máy yếu), sửa các lỗi tìm được
- [ ] **1.3** Đo thời gian khung hình trên máy thật, gồm cả bước đưa hình lên màn hình; `--stats` cho cả Android. Đặt mức mục tiêu cho 60 Hz và 120 Hz
- [ ] **1.4** Nhịp khung hình theo màn hình: `CADisplayLink` trên iOS, `Choreographer` trên Android, thay cho bộ hẹn giờ hiện nay. Rune: `Choreographer` và `CADisplayLink`, tính animation theo thời điểm khung hình sẽ hiện
- [~] **1.5** Chỉ vẽ lại vùng thay đổi, để màn hình gần như tĩnh không tốn pin. Đã có: không vẽ khung hình nào khi không có gì đổi (đo trên simulator: 0% CPU trong 15 giây đứng yên). Còn lại: khi có một phần đổi thì vẫn vẽ lại cả màn hình
- [~] **1.6** Vẽ bằng GPU. Đã chạy trên iOS simulator (Metal) và Android emulator (OpenGL ES). Còn phải kiểm tra Vulkan trên máy Android thật
- [~] **1.7** Vòng đời app. Đã có `ScenePhase` trong environment (3.10), không vẽ khi app chạy nền, bỏ ảnh không còn trên màn hình khi iOS hoặc Android báo thiếu bộ nhớ, và tạo lại surface khi GPU báo mất (`Lost`). Hai việc sau chưa gây ra được trên simulator nên chưa thấy chạy thật. Chưa chạy trên Android
- [~] **1.8** Khôi phục trạng thái khi hệ thống hủy rồi tạo lại app. `#[scene_storage("khóa", mặc định)]` trên iOS lưu cùng scene qua `NSUserActivity`, nhận cả `Vec`: `#[scene_storage("path")] path: Vec<Route>` đưa thẳng vào `NavigationStack(path: $path)` thì các trang đang mở có lại sau khi app bị tắt (đã thử: tắt app đang chạy nền rồi mở lại). Tab và hàng đang xem giữ bằng cùng cách, như SwiftUI. Còn lại: Android; `NavigationPath` nhiều kiểu chưa lưu được, dùng `Vec` của một enum
- [~] **1.9** Xoay màn hình, iPad và máy gập. Đã có: `HorizontalSizeClass` và `VerticalSizeClass` trong environment, theo UIKit trên iOS và theo cửa sổ ở nơi khác; giữ nguyên state khi đổi cỡ. iPhone Duo như iOS: thanh công cụ (chỉ icon) và tab nằm trong cột bên cạnh, dưới đồng hồ, khi gập và khi mở nằm ngang; đã so trên simulator lúc gập, mở và xoay. iPad: đã đo và so bố cục trên iPad Pro 13" trước đây; các phần thêm sau đó mới chỉ xem bằng Snapshot cỡ iPad và Duo mở. **Chưa so được với iPad thật:** kéo đổi cỡ cửa sổ (Stage Manager, Split View), bàn phím nổi, con trỏ chuột. Còn lại: Android
- [ ] **1.10** Vùng an toàn và chiều cao bàn phím trên Android 8–10. App cài được từ Android 8 nhưng API đang dùng cần Android 11
- [ ] **1.11** Cử chỉ quay lại có xem trước của Android; hiện đang tắt trong manifest. Rune: chuyển tiến độ vuốt của hệ thống thẳng vào animation chuyển trang
- [ ] **1.12** Đo và giảm thời gian mở app, bộ nhớ và dung lượng cài đặt. APK của showcase hiện 4 MB; lần mở đầu phải biên dịch shader, nên lưu lại pipeline cache. Rune: tạo thiết bị GPU và biên dịch shader trên luồng nền ngay khi mở app, trong lúc hệ điều hành dựng cửa sổ
- [ ] **1.13** Báo lỗi cho wgpu hoặc Google: trình điều khiển Vulkan của Android emulator crash ở lần `vkQueueSubmit` thứ hai, vì đọc `pWaitSemaphoreValues` cả khi chỉ chờ semaphore binary. Sửa xong thì bỏ nhánh dự phòng trong `gpu.rs`
- [ ] **1.14** Thay `NativeActivity` bằng Activity và View riêng viết bằng Java, giấu trong `rustui-shell`. Đóng gói sẵn bản đã biên dịch để người viết app không cần JDK. Mở đường cho 2.1, 4.1, 1.4, 1.11 và 7.8

## 2. Nhập liệu và văn bản

- [~] **2.1** Bộ gõ đầy đủ: chữ đang soạn, gợi ý, tự sửa, gõ vuốt, Telex/VNI, tiếng Trung, Nhật, Hàn. **iOS xong:** `UITextInput` viết bằng Rust (`rustui-shell/src/ios/input.rs`) chỉ chuyển tiếp, văn bản nằm trong `Editor` của core; đã gõ thử Telex, romaji, Hàn và bính âm trên simulator. Còn thử trên máy thật: gõ vuốt, đọc chính tả, tự điền mật khẩu; chưa vẽ gạch chân lỗi chính tả và dự đoán chữ xám. **Android chưa làm**, cần `InputConnection` và 1.14
- [~] **2.2** Di chuyển con trỏ và xóa theo ký tự người dùng nhìn thấy (grapheme). Xong ở core nên có trên mọi nền tảng; chưa chạy trên Android. Chưa đi theo chiều nhìn trong chữ viết từ phải sang trái
- [~] **2.3** Chọn văn bản: nhấn giữ, chạm đúp, chạm ba, tay cầm kéo, kính lúp. Xong, đã so với ô nhập SwiftUI trên simulator; chưa chạy trên Android. Chưa có bôi đen bằng chuột trên desktop
- [~] **2.4** Cắt, sao chép, dán, chọn, chọn tất cả. iOS dùng menu của hệ thống (`UIEditMenuInteraction`), vì menu tự vẽ sẽ bị hỏi quyền mỗi lần dán; nơi khác vẽ menu bằng kính. Clipboard hệ thống có trên iOS và macOS. **Android** mới chỉ dán được trong app, cần gọi `ClipboardManager`
- [~] **2.5** Tự cuộn để ô đang gõ không bị bàn phím che; `.scrollDismissesKeyboard`. Xong trên iOS, trừ việc bàn phím chạy theo ngón tay: `.interactively` ẩn bàn phím khi ngón tay chạm tới nó. Mặc định cuộn không ẩn bàn phím, đúng như đo được trên iOS 27.3
- [~] **2.6** `#[focus_state]`, `.focused($x)`, `.focused($x, equals: ..)`, chuyển ô bằng `.onSubmit` hoặc phím Tab (desktop). Xong ở core; chưa chạy trên Android. Không làm `.defaultFocus`: đo trên iOS 27.3 thì SwiftUI bỏ qua nó trên iPhone và iPad, kể cả trong sheet
- [~] **2.7** `.keyboardType`, `.submitLabel`, `.textContentType`, `.autocorrectionDisabled`, `.textInputAutocapitalization`. Xong trên iOS; tự điền mật khẩu và mã OTP chỉ thử được trên máy thật. Android bỏ qua những giá trị này, cần 1.14
- [~] **2.8** `TextEditor` và `TextField(axis: .vertical)` tự cao lên theo `.lineLimit(1..=4)`. Xong ở core; chưa chạy trên Android
- [~] **2.9** Hoàn tác và làm lại, nối với `NSUndoManager` trên iOS (lắc máy, vuốt ba ngón, ⌘Z). Đã thử ⌘Z trên simulator
- [~] **2.10** Phím tắt với bàn phím cứng: phím bổ trợ, chọn bằng Shift, di chuyển theo từ. Viết cho desktop; trên iOS đã thử ⌘A và ⌘Z, còn phím mũi tên do UIKit xử lý và chưa thử được
- [~] **2.11** `TextField(value:format:)` cho số, phần trăm, tiền và ngày. Như iOS: giá trị đổi ngay khi gõ được phần đọc được, và chữ lẫn giá trị được chỉnh gọn khi rời ô (9,505 thành 9,5); `Option` rỗng thành `None`. Chưa chạy trên Android
- [~] **2.12** `Text` phong phú: Markdown trong khóa dịch, link chạm được (cả URL và email viết trần), `AttributedString` với `range_of`/`update`, `Text + Text`, ảnh và icon lẫn trong chữ, gạch chân và gạch ngang có kiểu nét. Khác iOS: chữ đậm bên trong nhãn của link vẫn đậm, iOS bỏ đi. Chưa có: `inlinePresentationIntent`, đoạn văn và danh sách Markdown (SwiftUI cũng không vẽ). Chưa chạy trên Android
- [~] **2.13** Font theo tên: `Font.custom("Tên", size:, relativeTo:)` và `fixedSize:`, nhận tên họ font, tên đầy đủ và tên PostScript; file đặt trong `resources/fonts`. Có `.fontDesign` (serif, rounded, monospaced) và `.fontWidth` lấy font của hệ thống. Còn lại: `.fontWidth` chỉ có tác dụng trên hệ điều hành Apple, nơi khác không có font như vậy. Chưa chạy trên Android
- [~] **2.14** `.lineSpacing`, `.kerning`, `.tracking`, `.baselineOffset`, `.minimumScaleFactor`, `.truncationMode`, `.textCase`, `.lineLimit(_, reservesSpace:)`, `.textSelection(.enabled)`. Menu khi chọn chữ có Sao chép và Chọn tất cả; chưa có Tra cứu, Dịch và Chia sẻ của hệ thống. Chưa chạy trên Android
- [~] **2.15** Kiểm tra emoji màu và chữ phức tạp (Ả Rập, Thái, Hindi) trên cả hai nền tảng. Emoji trước đây không hiện ở đâu cả; nay hiện trên iOS và macOS (CoreText vẽ, vì font của iOS dùng định dạng riêng), Android đã viết nhưng chưa chạy. Ả Rập, Thái, Hindi hiện đúng trên macOS. **iOS thiếu nhiều chữ Hán giản thể:** font PingFang của hệ thống dùng `hvgl` mà thư viện vẽ chưa đọc được, tạm lấy font Nhật thay

## 3. State và hiệu năng

Những việc ghi `[~]` dưới đây đã có test, có ví dụ trong showcase (`examples/showcase/src/data.rs`) và README. Ba app mẫu (9.11) dùng phần lớn và đã chạy trên iOS simulator; chưa chạy trên Android.

- [~] **3.1** Chỉ chạy lại `body` của view có đọc state vừa đổi. State nhớ view nào đã đọc nó; cây view được giữ lại và chỉ thay phần chạy lại (`component.rs`). Nút, ô nhập, tab bar, sheet cũng tự cập nhật riêng. Còn lại: khi `body` trả về số view khác trước mà bên ngoài có modifier như `.padding()`, view cha cũng chạy lại một lần
- [~] **3.2** `#[observable]` cho mô hình dữ liệu dùng chung, theo dõi tới từng trường; `#[state_object]` để view tạo và giữ mô hình; `$cart.coupon` là binding tới một trường, dùng được cả với struct thường trong `#[state]`. Không cần `@Bindable`: `$` dùng thẳng được trên mọi mô hình
- [~] **3.3** Bỏ qua view con khi đầu vào không đổi. Như SwiftUI, việc này tự động, so từng trường bằng `==`; `.equatable()` chỉ để thay bằng `==` của riêng view. Closure không so được, nên view nhận closure luôn chạy lại theo cha
- [~] **3.4** `.task { }` và `.task(id:)`: chạy trên luồng chính, ghi thẳng được vào state, tự hủy khi view biến mất. Kèm `sleep`, `detached` và `Task`
- [~] **3.5** Async runtime: RustUI tự chạy future trên luồng chính, không phụ thuộc runtime nào. App dùng Tokio gọi `task::set_context` một lần; đã thử với socket và timer của Tokio 1.55
- [~] **3.6** `List` chỉ tạo các hàng gần vùng đang thấy, kể cả hàng cao thấp khác nhau; chỉ cuộn thì không chạy lại hàng nào; hàng ra khỏi màn hình vẫn giữ state. Còn lại: `Section` nằm trong view tự viết, và `ForEach` có gắn `.onAppear`, `.task` hay `.animation`, vẫn được tạo cả một lượt
- [~] **3.7** `LazyVStack`, `LazyHStack`, `LazyVGrid`, `LazyHGrid` nhận nội dung thường, hàng dài ngắn tùy ý, và dùng chung phần lõi với `List`. Ô trong lưới cao được bằng ô cao nhất của hàng, `alignment:` cho lưới hẹp hơn chỗ của nó. Còn lại: xem 5.14
- [~] **3.8** Nhớ kết quả layout của cây con không đổi. Có sẵn nhờ 3.1: phần giữ lại không phải đo và xếp lại
- [~] **3.9** `#[app_storage("khóa", mặc định)]`: số, chữ, bool, `Vec<u8>`, `Option` và enum tự khai báo qua `AppStorageValue`. iOS dùng `UserDefaults`, máy tính dùng `settings.toml` trong thư mục cấu hình. Còn lại: `SharedPreferences`; trên Android giá trị mất khi app đóng, và app in một dòng nhắc về điều đó
- [~] **3.10** Environment: `ScenePhase`, `dynamicTypeSize` và các cài đặt trợ năng (4.5), `layoutDirection`, `HorizontalSizeClass`, `VerticalSizeClass`, `OpenUrlAction`, `EditMode`, `Locale` (thay bằng `.environment(Locale("vi"))`), và `EnvironmentKey` với giá trị mặc định: đọc bằng `#[environment(Density)]`, thay bằng `.environment(Density, 0.8)`. `ScenePhase` trên iOS đi đúng thứ tự inactive, background, inactive, active. Chưa chạy `ScenePhase` trên Android
- [~] **3.11** `PreferenceKey` với `.preference` và `.onPreferenceChange`; `.onGeometryChange`, báo cả khi cuộn
- [~] **3.12** Bộ benchmark. Đã có `cargo run --release -p rustui --example bench`, chạy vài giây, không cần GPU: danh sách dài, nhiều chữ, nhiều animation, kèm số lần chạy `body`. View lớn không còn làm trình biên dịch tốn nhiều phút và nhiều GB: kiểu của view không lặp lại trong modifier, có test cho từng modifier. Còn lại: báo khi chậm đi
- [~] **3.13** Giá trị đổi liên tục (vị trí cuộn, kéo) gắn thẳng vào độ mờ, vị trí, tỉ lệ, góc xoay mà không chạy lại `body`: `.visualEffect { |effect, geometry| .. }` như SwiftUI. Không cần kiểu riêng như `Live<T>`
- [~] **3.14** Chỉ lấy kết quả mới nhất, có chờ gõ xong: `.task(id: query) { sleep(..).await; .. }`, vì `id` mới hủy việc cũ. Không cần kiểu riêng như `Latest<T>`
- [~] **3.15** Gán state bằng đúng giá trị cũ thì không chạy lại gì, khi kiểu có `==`; áp dụng cho `#[state]`, `#[observable]` và binding. Kiểu không có `==` vẫn chạy lại như trước. Chưa chạy trên Android

## 4. Trợ năng và bản địa hóa

Những việc ghi `[~]` dưới đây đã có test, có ví dụ trong showcase (`examples/showcase/src/access.rs`) và đã thử trên iOS simulator. Android thì chưa có gì.

- [~] **4.1** Cây trợ năng cho VoiceOver và TalkBack. Đã xem AccessKit và không dùng: bản iOS (`accesskit_ios` 0.3) thiếu hành động tùy chỉnh, cử chỉ thoát, vùng chặn phía sau sheet, đọc số trang khi cuộn, và bắt đẩy cả cây sang trước. Cây của RustUI (`accessibility.rs`) không phụ thuộc nền tảng, chỉ dựng khi hệ thống hỏi; iOS nối vào UIKit. Đã thử bằng VoiceOver trong simulator: đi qua từng phần tử, tự cuộn tới hàng chưa thấy, vuốt để chỉnh giá trị, gõ chữ, con trỏ theo trang, sheet, alert và menu. Kích hoạt, hành động tùy chỉnh và cử chỉ thoát mới thử bằng cách gọi thẳng, vì chạm giả lập không đi qua VoiceOver. Còn lại: TalkBack, máy thật, Switch Control
- [~] **4.2** Nhãn, giá trị, gợi ý, vai trò và hành động cho mọi thành phần có sẵn, so với cây mà SwiftUI đưa ra: cả hành động khi vuốt, xóa và dời hàng, lịch, bánh xe, bảng màu, đồng hồ đo, huy hiệu, trang vuốt, menu lồng nhau và thanh kéo của sheet. Lời đọc của framework có 32 bản dịch của Apple. Còn lại: Android; tên màu ngoài iOS hiện là mã như `#FF0000`
- [~] **4.3** `.accessibilityLabel`, `Value`, `Hint`, `Hidden`, `Identifier`, `AddTraits`, `RemoveTraits`, `SortPriority`, `.accessibilityElement(children:)`, `.accessibilityAction`, `.accessibilityAdjustableAction`, `.accessibilityFocused`, `#[accessibility_focus_state]`, `Image(decorative:)`, `AccessibilityNotification.Announcement`. Còn lại: `accessibilityRotor`, `accessibilityRepresentation`, `accessibilityChartDescriptor`
- [~] **4.4** Cỡ chữ theo cài đặt hệ thống (Dynamic Type) với bảng cỡ của iOS, `.dynamicTypeSize(..)`. Thanh điều hướng, tab bar, lịch và bánh xe giữ nguyên như iOS; hàng có nhãn và giá trị xếp dọc ở các cỡ trợ năng. Có test cho mọi màn hình showcase ở cỡ lớn nhất, cả hai chiều. `#[scaled_metric(16, relativeTo: .title)]` lớn theo cỡ chữ, khớp số của SwiftUI ở cả 12 cỡ. Còn lại: giữ lâu trên tab bar để xem mục phóng to, bảng (`Grid`) nhiều cột ở cỡ lớn nhất, Android
- [~] **4.5** Giảm chuyển động, tăng tương phản, chữ đậm, giảm trong suốt. Áp dụng ngay khi đổi trong Cài đặt; app đọc được qua environment. Khi giảm trong suốt, kính, thanh điều hướng và đầu mục dính đều đặc và có viền. Còn lại: Android; animation do app tự viết không bị tắt, giống SwiftUI
- [~] **4.6** Layout phải sang trái cho tiếng Ả Rập và Do Thái: tự theo ngôn ngữ, hoặc đặt bằng `.environment(LayoutDirection::RightToLeft)`; gồm vuốt quay lại, vuốt hàng, slider, tab, menu, sheet, icon có hướng và hình tự vẽ. Còn lại: con trỏ đi theo chiều nhìn trong ô nhập (2.2), Android
- [~] **4.7** Bản dịch: mỗi ngôn ngữ một file `resources/strings/<ngôn ngữ>.toml`, có chuỗi theo khóa, giá trị theo tên, số nhiều theo CLDR, đổi ngôn ngữ khi đang chạy. Chữ của chính framework ("OK", "Sửa", "Xong", "Xóa", "Hôm nay"…) nằm trong `built_in.rs`, 32 bản dịch lấy từ iOS 27. Lời chỉ để đọc lên nằm riêng trong cùng file, nên không tự dịch chữ của app. Đã thử đọc ngôn ngữ của app trên iOS simulator, chưa thử trên Android. Lời xin quyền được dịch (7.1). Chưa có: dịch tên app
- [~] **4.8** Định dạng ngày, số, phần trăm, tiền tệ theo ngôn ngữ (ICU4X): `Text(price, format: .currency(code: "VND"))`, `.number`, `.percent`, `.dateTime(date:time:)`, nhận cả `Date` và `SystemTime`. Số trong chuỗi dịch nay cũng viết theo ngôn ngữ, có dấu ngăn hàng nghìn, như SwiftUI. Đã so với Foundation ở 7 ngôn ngữ: số, phần trăm và tiền giống hệt, ngày khác vài chữ. Giờ theo cài đặt 12/24 giờ của máy trên iOS. Tiếng Anh ở vùng không nói tiếng Anh viết như iOS: ở Việt Nam là `15 Nov 2023`, `05:13`, `12.345,6`. Còn lại: các ngôn ngữ khác ở vùng lạ, đơn vị đo, thời gian tương đối
- [~] **4.9** Kiểm tra tự động trong test: `host.accessibility_audit()` báo thiếu nhãn, tương phản thấp, vùng chạm quá nhỏ. Mốc là 28 pt, mức thấp nhất trong hướng dẫn của Apple; 44 pt là mức nên có, và chính nhiều nút của iOS thấp hơn thế. Tương phản 4,5 (chữ từ 18 pt: 3), chấp nhận nếu đạt khi người dùng bật tăng tương phản, như cách Apple tính. Còn lại: chữ nằm trên ảnh, chữ bị cắt bớt

## 5. Đủ bộ thành phần giao diện

### Điều hướng và trình bày

- [~] **5.1** `NavigationStack(path: $path)` với `NavigationPath` hoặc `Vec`, `NavigationLink(value:)`, `.navigationDestination(for:)`, `(isPresented:)` và `(item:)`: mở nhiều trang từ code, quay về gốc, mở app ngay ở trang sâu. Lưu và khôi phục đường dẫn: xem 1.8. Chưa chạy trên Android
- [~] **5.2** `.fullScreenCover`, `.popover`, `.confirmationDialog`: có đủ, cover nhận cả `item:` và `onDismiss:`. Chưa chạy trên Android
- [~] **5.3** `.sheet(item:)`, `onDismiss:`; nhiều mức cao (`.medium`, `.large`, `.height`, `.fraction`), kéo giữa các mức bằng thanh kéo hoặc bằng chính nội dung cuộn, `selection:`, `.presentationDragIndicator`, `.interactiveDismissDisabled`. Chưa chạy trên Android
- [~] **5.4** `Menu` và `.contextMenu` có xem trước, kể cả xem trước tùy chỉnh (`preview: { .. }`). Có menu lồng nhau, `Picker`, `Toggle`, `Section` và `ControlGroup` trong menu; giữ rồi trượt ngón tay để chọn; menu dài hơn màn hình thì cuộn; `.menuOrder`. Chưa chạy trên Android
- [~] **5.5** Toolbar theo vị trí (trái, phải, giữa, đáy, trên bàn phím, `.cancellationAction`, `.confirmationAction`), `ToolbarSpacer`, `.navigationSubtitle`, `.toolbarTitleMenu`, `.toolbarBackground`, `.toolbarBackgroundVisibility`, `.toolbarColorScheme`; đã so với SwiftUI trên iPhone Duo và 18 Pro Max. Khác iOS 27.3: tiêu đề lớn không bị nền của thanh che mất. Chưa chạy trên Android
- [~] **5.6** `.searchable` với `isPresented:`, `.searchSuggestions`, `.searchCompletion`, `.searchScopes(_, activation:)`, nút xóa chữ và `ContentUnavailableView::search`. Còn lại: token, `placement:`. Chưa chạy trên Android
- [~] **5.7** Tab: chọn theo giá trị bất kỳ (`Tab(.., value: .home)`), thanh ở trên và thanh bên trên iPad (`.tabViewStyle(.sidebarAdaptable)`, `TabSection`), cột bên cạnh trên iPhone Duo, huy hiệu (`.badge`), kiểu vuốt trang (`.tabViewStyle(.page)`), chạm lại tab đang xem để về trang đầu rồi lên đầu trang, ẩn thanh tab và thanh điều hướng bằng `.toolbar(.hidden, for:)`, `.navigationBarBackButtonHidden()`. Chưa chạy trên Android
- [~] **5.8** `NavigationSplitView` hai và ba cột (chọn hàng từ code cũng mở trang khi hẹp), `columnVisibility:`, `preferredCompactColumn:`, `.navigationSplitViewStyle`, `.navigationSplitViewColumnWidth`, nút hiện và ẩn cột, vuốt từ mép; thu thành từng trang khi hẹp và giữ nguyên state khi đổi qua lại. Còn lại: kéo để đổi độ rộng cột, thanh tìm kiếm trong cột. Chưa chạy trên Android
- [ ] **5.9** Toast và banner trong app. SwiftUI không có thứ này, nên chưa làm; app tự làm được bằng `.overlay` và transition

### Danh sách và cuộn

- [~] **5.10** `.refreshable { .. }`: kéo để làm mới, cho mọi `ScrollView` dọc và `List`. Chưa chạy trên Android
- [~] **5.11** `.swipeActions` hai bên, vuốt hết để chạy nút đầu, `.onDelete`, `.onMove` (tay nắm trong chế độ sửa, hoặc giữ hàng), `EditButton`, `.deleteDisabled`, `.moveDisabled`, chọn một hoặc nhiều hàng. Còn lại: dời nhiều hàng đã chọn một lúc (chưa rõ iOS làm gì: kéo bằng test tự động không dời được hàng nào trong app SwiftUI), dời giữa hai `ForEach`. Chưa chạy trên Android
- [~] **5.12** Kiểu danh sách `insetGrouped`, `grouped`, `plain`, `sidebar` (trên điện thoại giống `insetGrouped`, đúng như iOS); đầu mục của `plain` dính khi cuộn; `.listRowBackground`, `.listRowSeparator`, `.listRowInsets`, `.badge`. `sidebar` trong cột đầu của `NavigationSplitView` nằm thẳng trên nền cột. Còn lại: mũi tên của `Section(isExpanded:)` trong kiểu `sidebar`. Chưa chạy trên Android
- [~] **5.13** `.defaultScrollAnchor(.bottom)` bắt đầu ở cuối và giữ ở đó, như trong chat (đã đo trên iOS 27). `ScrollViewReader` và `.scrollPosition(id:)`, tới được cả hàng chưa tạo. `ScrollPosition` với `.scrollPosition($position)`: tới mép, tới view, tới điểm, và biết người dùng đã tự cuộn chưa. Chưa chạy trên Android
- [~] **5.14** `.scrollTargetBehavior(.paging)` và `(.viewAligned)`, `.scrollTargetLayout`, `.contentMargins`. Cuộn cả hai chiều cùng lúc: `ScrollView([.horizontal, .vertical])`. `LazyVStack(pinnedViews: [.sectionHeaders, .sectionFooters])`. Còn lại: `pinnedViews` cho lưới, `ScrollTargetBehavior` tự viết. Chưa chạy trên Android
- [~] **5.15** `DisclosureGroup`, `OutlineGroup`, `List(_, children:)` và `Section(isExpanded:)`, trong danh sách lẫn bên ngoài. VoiceOver biết nhóm đang mở hay đóng (`accessibilityExpandedStatus`), chưa nghe thử. Chưa chạy trên Android
- [~] **5.16** Header và footer của `Section` nhận chuỗi hoặc view bất kỳ. Chưa chạy trên Android

### Điều khiển

- [~] **5.17** `DatePicker`: thu gọn, lịch, bánh xe; giới hạn ngày; thứ tự, tên tháng, tên thứ và ngày đầu tuần theo ngôn ngữ (ICU4X). Bánh xe đi vòng cả ngày, tháng, giờ và phút, làm nhạt những gì không chọn được và tự quay về; nhãn nằm bên cạnh. `Date` là ngày giờ trên lịch, không có múi giờ. Còn lại: lịch không phải Gregory. Chưa chạy trên Android
- [~] **5.18** `Picker` với `.tag(..)`: kiểu menu (nay là mặc định, như SwiftUI), phân đoạn, trong danh sách, bánh xe, mở trang. Chưa chạy trên Android
- [~] **5.19** `ColorPicker`, `Gauge`, `ControlGroup`, `LabeledContent`, `GroupBox`, `ContentUnavailableView`. Bảng của `ColorPicker` có lưới và thanh trượt; chưa có phổ màu, ô nhập mã và ống hút. Chưa chạy trên Android
- [~] **5.20** `Link` và `openURL` (iOS, macOS), `ShareLink` cho chữ, địa chỉ, ảnh và file, một hoặc nhiều món (iOS). Còn lại: Android, `SharePreview` (tên và ảnh nhỏ trên bảng chia sẻ)
- [~] **5.21** `Stepper` và `Slider` cho mọi kiểu số (không có `in:` thì từ 0 tới 1), `step:`, nhãn hai đầu, `onEditingChanged:`; `Stepper(onIncrement:onDecrement:)`, `Stepper` không giới hạn; giữ nút thì chạy lặp và nhanh dần như iOS. Chưa chạy trên Android
- [~] **5.22** Kiểu tùy chỉnh: `ButtonStyle`, `ToggleStyle`, `LabelStyle`, `ProgressViewStyle`, `GaugeStyle`, viết bằng `::custom(|c| ..)`. Còn lại: `GroupBoxStyle`, `LabeledContentStyle`, `DatePickerStyle`, `MenuStyle`. Chưa chạy trên Android
- [~] **5.23** `.buttonBorderShape` (viên thuốc, chữ nhật bo góc, tròn), `.buttonRepeatBehavior(.enabled)`, `.controlSize`, `.buttonStyle(.borderless)`. Chưa chạy trên Android

### Layout và ảnh

- [~] **5.24** Giao thức `Layout` với `LayoutValueKey`; `Grid`/`GridRow` và các modifier của ô; `ViewThatFits`; `AnyLayout` đổi cách xếp mà giữ nguyên view. Còn lại: `Layout` có cache. Chưa chạy trên Android
- [~] **5.25** `.alignmentGuide`, căn chỉnh tùy chỉnh, `lastTextBaseline`, `.containerRelativeFrame`, `.safeAreaInset`. Căn chỉnh tùy chỉnh theo chiều ngang đi xuyên qua stack con và `.padding`; `.leading`, `.top` thì không, đúng như SwiftUI. Còn lại: căn chỉnh tùy chỉnh theo chiều dọc, và xuyên qua `.frame`. Chưa chạy trên Android
- [~] **5.26** `AsyncImage`: nội dung và ảnh chờ, từng giai đoạn (`AsyncImagePhase`), `transaction:`, `scale:`; dừng tải khi view biến mất. Bộ nhớ giữ 64 MB trong 5 phút, đĩa theo luật HTTP của `URLSession` (256 MB). Còn lại: bộ tải cho Android, Linux và Windows (app gắn được bằng `rustui::platform::set_fetch`; `ureq` với `rustls` sẽ thêm khoảng 1 tới 1,5 MB), và `asyncImageURLSession` của iOS 27
- [~] **5.27** Ảnh lớn giải mã ở luồng nền và thu nhỏ dần theo kích thước hiển thị; ảnh từ 512×512 trở xuống giải mã ngay để không nháy. Chưa chạy trên Android
- [~] **5.28** WebP (cả động), GIF động và SVG ở mọi nền tảng; HEIC và AVIF do ImageIO giải mã, chỉ có trên iOS và macOS. SVG trong `resources/images` thành đường vẽ khi biên dịch, có bản tối. Còn lại: SVG tải lúc chạy; SVG có mask, filter, clip path, pattern hoặc chữ báo lỗi biên dịch. HEIC mới thử trên macOS. Chưa chạy trên Android
- [~] **5.29** Hơn 100 icon có sẵn, có tên và cách đọc như SF Symbols nhưng tự vẽ (không dùng được SF Symbols trên Android vì giấy phép). App thêm icon bằng file SVG trong `resources/icons`, dùng ở `Image(.crab)`, `Label(_, image:)`, tab và trong chữ; chúng theo cỡ, độ đậm và màu của chữ. Còn lại: `renderingMode`, thêm icon. Chưa chạy trên Android
- [~] **5.30** Biểu đồ kiểu Swift Charts: `BarMark` (chồng, cạnh nhau, ngang), `LineMark`, `AreaMark`, `PointMark`, `RuleMark`, `SectorMark`, chú giải, nhãn trục, miền giá trị, thang màu, `annotation`, `chartXSelection`, `chartAngleSelection`; chuyển động khi dữ liệu đổi, cây trợ năng có từng giá trị (chưa nghe thử bằng VoiceOver). Còn lại: biểu đồ cuộn, tùy biến vạch trục (`AxisMarks`), thang log, biểu đồ 3D, đồ thị âm thanh của VoiceOver. Chưa chạy trên Android

## 6. Cử chỉ, animation và đồ họa

Ví dụ nằm ở tab Motion của showcase ([motion.rs](examples/showcase/src/motion.rs)). Android được hoãn: phần này chưa được biên dịch hay chạy trên đó.

- [~] **6.1** Cảm ứng nhiều ngón: mỗi ngón có cử chỉ riêng (kéo hai slider cùng lúc), và cử chỉ của app nhận mọi ngón trên view. Trên desktop, giữ Option khi kéo chuột là ngón thứ hai. Chưa chạy trên Android
- [~] **6.2** `MagnifyGesture`, `RotateGesture`, `SpatialTapGesture`. SwiftUI không có `ScrollView` phóng to được, nên có thêm `ZoomView(in: 1.0..=5.0) { .. }`: chụm, chạm đúp, kéo có quán tính, tới mép thì nhường cho trang bên cạnh. Còn lại: phóng to bằng VoiceOver. Chưa chạy trên Android
- [~] **6.3** `.gesture`, `.simultaneousGesture`, `.highPriorityGesture`, `sequenced`, `simultaneously`, `exclusively`, `updating` và `#[gesture_state]`. Còn lại: `GestureMask`, cử chỉ tự viết. Chưa chạy trên Android
- [~] **6.4** Kéo thả trong app: `.draggable(giá trị)`, có thể kèm view xem trước, và `.dropDestination(for:)`. Còn lại: giữa các app (cần `UIDragInteraction` của hệ thống), kéo nhiều thứ, tự cuộn khi kéo tới mép, hành động cho VoiceOver. Chưa chạy trên Android
- [~] **6.5** `.sensoryFeedback` và rung có sẵn của `Toggle`, `Slider` có nấc, bánh xe, menu khi nhấn giữ, kéo để làm mới. `.onLongPressGesture` không tự rung, đúng như SwiftUI. Simulator không rung nên chưa cảm nhận được trên máy thật; Android chưa có
- [~] **6.6** `matchedGeometryEffect` (view được xếp lại ở từng cỡ trên đường bay, không bị kéo giãn) và `.navigationTransition(.zoom(..))` với `.matchedTransitionSource`, kéo xuống hoặc vuốt phải để đóng; khi giảm chuyển động thì chỉ mờ dần. View có `GeometryReader` hoặc danh sách lazy bên trong thì được co giãn trên đường bay. Còn lại: chụm để đóng. Chưa chạy trên Android
- [~] **6.7** `PhaseAnimator`, `KeyframeAnimator`, `.repeatForever`, `.repeatCount`, `withAnimation(..) { } completion: { }`. Chưa chạy trên Android
- [~] **6.8** `#[animatable]` cho hình và view; `.contentTransition(.numericText())`; `.asymmetric`, `.push`, `.move(edge:)`, `.blurReplace`; `.scrollTransition`; `.symbolEffect` với `.bounce`, `.pulse`, `.rotate` (cả icon chuyển động một lượt, chưa theo từng lớp). Còn lại: các `.symbolEffect` khác, `Transition` tự viết. Chưa chạy trên Android
- [~] **6.9** `.blur` và vật liệu (`.ultraThinMaterial` tới `.ultraThickMaterial`) cho nền và hình bất kỳ, màu đã so với SwiftUI. Chưa chạy trên Android
- [~] **6.10** Bóng theo đúng hình của view. Nền chữ nhật bo góc đặc vẫn vẽ bằng cách nhanh. Độ nhòe trước đây chỉ bằng nửa SwiftUI, nay đã khớp. Chưa chạy trên Android
- [~] **6.11** `RadialGradient`, `AngularGradient`, `Gradient(stops:)`, `mask`, `blendMode`, độ sáng, độ bão hòa, tương phản, sắc độ, đảo màu, `compositingGroup`. Còn lại: `plusDarker` (bộ vẽ chưa có), `MeshGradient`, tô chữ bằng gradient. Chưa chạy trên Android
- [~] **6.12** `Canvas` vẽ hình, chữ và ảnh; `TimelineView(.animation)`, `(.periodic(by:))`, `(.everyMinute)`. Còn lại: `Canvas` có `symbols:`. Chưa chạy trên Android
- [~] **6.13** `StrokeStyle` (đầu nét, góc nối, nét đứt chạy được), `strokeBorder`, `inset`, `UnevenRoundedRectangle`. Chưa chạy trên Android
- [~] **6.14** `rotation3DEffect` có phối cảnh, chạm đúng chỗ nhìn thấy. Chưa chạy trên Android
- [ ] **6.15** Màu dải rộng Display P3. `wgpu` 30 cho chọn `ExtendedSrgb` với định dạng `Rgba16Float`, giữ nguyên cách hòa màu hiện nay; đổi lại mỗi khung hình tốn gấp đôi bộ nhớ và băng thông, nên phải đo trên máy thật trước
- [~] **6.16** So cử chỉ và animation với SwiftUI trên simulator: đường cong lò xo, đổi hướng giữa chừng, chuyển trang, thứ tự ưu tiên của cử chỉ. Các lò xo có sẵn trước đây sai (`.snappy`, `.spring`, mặc định). Còn lại: đà cuộn và độ nảy của `ScrollView`, máy thật 120 Hz
- [x] **6.17** Liquid Glass: `glassEffect`, `GlassEffectContainer`, nút `.glass`/`.glassProminent`, kính cho tab bar, thanh điều hướng, sheet, alert, thấu kính khi kéo toggle, slider, picker và tab
- [x] **6.18** Chữ và icon trên kính tự đổi sáng/tối theo nội dung phía sau: không cần làm. Đã thử trên iOS 27.3, tab bar và nút trên thanh giữ nguyên màu chữ khi nền phía sau chuyển từ trắng sang đen
- [~] **6.19** `glassEffectID`: miếng kính này đổi hình thành miếng khác cùng id; miếng biến mất nhập lại vào miếng gần nhất; nội dung đi theo kính. Còn lại: kính biến thành sheet, `glassEffectUnion`. Chưa chạy trên Android
- [x] **6.20** Tab bar thu nhỏ khi cuộn, tab tìm kiếm tách riêng, phụ kiện phía trên tab bar
- [~] **6.21** Nút trên thanh điều hướng và thanh đáy đứng yên và biến hình khi chuyển trang. Chưa chạy trên Android
- [~] **6.22** Màu nhấn chuyển sang xám khi có sheet, alert, hộp xác nhận hoặc popover ở trên. Đo lại thì chỉ phần tô màu đổi, còn chữ giữ nguyên; màu do app đặt bằng `.tint` chỉ đổi ở `Slider`; menu không làm xám. Chưa chạy trên Android
- [~] **6.23** `scrollEdgeEffectStyle(.soft hoặc .hard, for:)` cho mép trên và mép dưới. Còn lại: mép trái, phải. Chưa chạy trên Android
- [~] **6.24** Góc bo liên tục theo đường cong của Apple cho mọi hình; kính dùng đường lũy thừa gần nhất (lệch tối đa 0,3% bán kính). Chưa chạy trên Android
- [~] **6.25** So từng màn hình với SwiftUI bằng số, sáng và tối, trên iPhone Duo và 18 Pro Max: `Form`, các kiểu `List`, thanh, tab, sheet, alert, menu, picker, ngày giờ, `Gauge`, nút, ô nhập, tìm kiếm. Số đo ở [docs/src/ios-27-metrics.md](docs/src/ios-27-metrics.md), test ở `crates/rustui/tests/exact.rs`. Còn khác: màu của hàng trên sheet kính, độ sáng bên trong kính (khoảng 5 mức), picker phân đoạn cỡ lớn, bánh xe ngày không đi vòng, nhãn cạnh bánh xe ngày, đường kẻ trên hàng đang vuốt; `.hoverEffect` chưa đo được. Chưa so trên iPad. Chưa chạy trên Android

## 7. Kết nối với hệ điều hành

- [~] **7.1** Mẫu plugin, viết ở [docs/src/native.md](docs/src/native.md): gọi iOS từ Rust qua `objc2`, kết quả trả về sau thành future bằng `with_checked_continuation` (dùng trong `.task`), `rustui::ui_kit` có `present`, `keep`, `load_framework`. Crate khai báo trong `Cargo.toml` của nó: `usage_descriptions` (lý do app phải ghi), `info_plist`, `permissions` của Android; `cargo rustui` gom từ mọi crate app dùng, thiếu lý do thì dừng trước khi biên dịch và in sẵn đoạn cần điền. Lý do được dịch theo `resources/strings`. Quyền từ Apple đặt ở `[package.metadata.rustui.entitlements]`, mới có tác dụng trên simulator (máy thật chờ 8.6). Còn lại: mẫu gọi Java trên Android (cần 1.14)
- [~] **7.2** Mở link, deep link, universal link và app link. Mở được link ra ngoài trên iOS và macOS (`Link`, `OpenUrlAction`). Chiều ngược lại trên iOS: `url_schemes = ["my-app"]` trong `Cargo.toml` và `.onOpenURL { |url| .. }`, đã thử khi app đang chạy và khi app chưa mở. Universal link: code nhận có rồi, chưa thử được vì cần tên miền và ký app. Còn lại: Android
- [~] **7.3** Trait `Permission`: `Camera.request().await`, `Location`, `Notifications`, cùng một kiểu trả lời `PermissionStatus`; `open_settings()` mở trang cài đặt của app (chưa thử). Micro, danh bạ, lịch làm được theo cùng mẫu. Còn lại: Android
- [~] **7.4** Trên iOS: `PhotosPicker` và `.photosPicker` (một hoặc nhiều ảnh, không cần xin quyền), `.fileImporter`, `.fileExporter`, `.quickLookPreview`, `ShareLink` cho ảnh và file; trên Mac dùng hộp chọn file của máy. Máy ảnh là `.cameraCapture` trong crate `rustui-camera`: simulator không có máy ảnh nên mới thử được lời báo thiếu. Còn lại: Android, thử máy ảnh trên máy thật, tiến độ tải ảnh từ iCloud
- [~] **7.5** Thông báo trên iOS: `UserNotificationCenter` hẹn giờ hoặc theo lịch, nút bấm, ô trả lời, số trên icon; chạm vào thì app nhận ở `.onNotificationResponse` và `.onOpenURL`, kể cả khi chạm làm app khởi động. Push: lấy token bằng `register_for_remote_notifications`, đã lấy được token thật trên simulator, và nhận thông báo từ `xcrun simctl push`. Còn lại: ảnh trong thông báo, thông báo ngầm, gửi từ máy chủ thật tới máy thật, Android (FCM)
- [~] **7.6** `Keychain` (iOS, macOS); crate `rustui-authentication` cho Face ID, Touch ID và mật mã máy, đã thử Touch ID trên simulator iPhone Duo. Keychain của iOS cần app có `application-identifier`: `cargo rustui ios` ghi vào chương trình như Xcode làm. Còn lại: khóa bí mật bằng khuôn mặt (`SecAccessControl`), Android (Keystore)
- [~] **7.7** Thư mục (`documents_directory`, `caches_directory`, `application_support_directory`, `temporary_directory`), trạng thái mạng (`NetworkMonitor`), vị trí (crate `rustui-location`: một lần hoặc theo dõi), HTTP cho app (`UrlSession` với phương thức, header, nội dung, thời hạn; JSON do app chọn thư viện). Còn lại: cảm biến (simulator không có số liệu để thử), SQLite (dùng `rusqlite` được ngay, chưa có ví dụ), tải file lớn có tiến độ, Android ngoài thư mục
- [~] **7.8** `UIViewRepresentable` và `UIViewControllerRepresentable`: tạo, cập nhật, dọn, coordinator, kích thước như SwiftUI (đo trên iOS 27.3). View gốc nằm sau hình RustUI vẽ, và lộ ra qua lỗ cắt trong hình đó, nên nút, thanh và sheet ở trước đều đúng thứ tự; bo góc, xoay, trong suốt, bóng, cuộn đều theo kịp từng khung hình. Có `WebView`, `Map`, `VideoPlayer` ở crate riêng. Giới hạn: kính và vật liệu ở trước không thấy view gốc mà lấy màu nền trang; hiệu ứng nhòe, đổi màu, 3D không tác động tới nó. Còn lại: `Annotation` và đường vẽ trên bản đồ, chọn điểm trên bản đồ, `mapControls`, quảng cáo, `NSViewRepresentable`, Android
- [ ] **7.9** Nhúng RustUI vào app iOS hoặc Android có sẵn. Đã xem xét, chưa làm: `rustui-shell` dựa vào vòng lặp của winit (không trả quyền điều khiển lại), và bàn phím, trợ năng, view gốc đều giữ một bản chung cho cả app. Cần một `UIView` tự lo nhịp vẽ (`CADisplayLink`), chạm và vùng an toàn, tách các bản chung đó theo từng view, rồi đóng gói thành `.xcframework`
- [ ] **7.10** Mua trong app (StoreKit, Play Billing)
- [ ] **7.11** Tác vụ nền
- [ ] **7.12** Widget và Live Activity: khảo sát phần nào làm được, vì iOS bắt buộc widget dùng SwiftUI
- [ ] **7.13** Desktop chính thức: macOS, Windows, Linux với menu, nhiều cửa sổ, hover (`.hoverEffect`, `.onHover`), phím tắt (`.keyboardShortcut`), con trỏ chuột. **Đã có** `.keyboardShortcut`, `.onHover` và `.hoverEffect` cho iPad và cho cửa sổ trên máy tính; phím tắt đã chạy trên simulator iPhone Duo, con trỏ mới có test, chưa thử trên iPad. Còn thiếu cho iPad: cuộn bằng bàn di, con trỏ đổi hình theo nút, `.onKeyPress`
- [ ] **7.14** Web qua WebAssembly

## 8. Công cụ cho lập trình viên

- [~] **8.1** Hot reload: `cargo rustui run --hot` (cửa sổ trên Mac) và `cargo rustui ios --hot` (simulator). Sửa thân hàm bất kỳ, màu, bản dịch hay ảnh là thấy ngay (khoảng 0,7–1,7 giây với app nhỏ, tùy ổ đĩa), giữ nguyên state, trang đang mở, sheet và vị trí cuộn. Cách làm: chỉ biên dịch crate của app, nối các file object thành một dylib nhỏ dùng lại mọi thứ có sẵn trong app đang chạy, rồi đổi view gốc. View được nhận lại theo tên kiểu và thứ tự trong view chứa nó (`rustui-core/src/hot.rs`), vì kiểu của view đổi theo mọi thứ bên trong. Khi trường của một kiểu đổi (hoặc hằng số mà kiểu dùng, `macro_rules!` tạo ra kiểu, `Cargo.toml`), app tự chạy lại từ đầu và nói lý do. Không dùng `subsecond` 0.7.10: thư viện đó chỉ có phần nạp bản vá, còn phần tạo bản vá nằm trong CLI riêng của họ; cách ở trên không thêm thư viện nào vào app. Bản release không có gì của phần này. Giới hạn: `static` của app về giá trị đầu sau mỗi lần sửa; `.onAppear` và `.task` chạy lại nếu số modifier quanh view đổi; việc đang chạy dở vẫn theo code cũ. Còn lại: Android, máy thật, Linux và Windows
- [~] **8.2** Lệnh `cargo rustui`, cài bằng `cargo install --git`, dùng được trong mọi thư mục: `new`, `run`, `ios`, `android`, `snapshot`, `preview`, `devices`, `doctor`. Tự tìm Xcode, tự mở simulator, tự nhận app trong thư mục đang đứng. `--watch` biên dịch và chạy lại khi lưu file. Mã ở `crates/cargo-rustui`; `cargo xtask` vẫn chạy được trong repo này. Phần Android chưa chạy lại từ khi đổi
- [~] **8.3** `cargo rustui new`: app mẫu có đếm số, bản dịch, màu sáng/tối, icon, `#[preview]` và test bằng `TestApp`; chạy được ngay trên iOS simulator, chưa thử trên Android
- [~] **8.4** Khai báo trong `Cargo.toml`: tên, định danh, số build, hướng xoay, quyền của Android, và mọi khóa Info.plist qua `[package.metadata.rustui.info_plist]`, gồm cả phần các crate khai báo (7.1). Icon là `resources/icon.png` và `icon.dark.png` (1024 × 1024). Còn lại: màn hình khởi động, icon thích ứng của Android, bản icon một màu
- [~] **8.5** Tài nguyên: `rustui::resources!()` đọc `resources/colors.toml` và `resources/images/tên[.dark][@2x].png` (cả JPEG, WebP, GIF, SVG), đều có bản sáng/tối; `resources/icons/*.svg` theo màu chữ; `resources/fonts`. Định dạng riêng, sửa được bằng mọi trình soạn thảo. Còn phải thử trên cả hai nền tảng, và thêm file khác, ảnh template tô theo màu chữ, PDF, bản tương phản cao, màu P3 ngoài sRGB (6.15), icon app (8.4). Những thứ chưa đọc được đều báo lỗi biên dịch
- [ ] **8.6** Bản phát hành: `.ipa` ký để lên App Store, `.aab` ký để lên Google Play, đủ kiến trúc máy
- [~] **8.7** `#[preview]` trước một hàm trả về view, có thể kèm tên. `cargo rustui preview [tên]` vẽ ra PNG, sáng và tối cạnh nhau trong `all.png`; `--watch` vẽ lại khi lưu file; `--window` mở trong cửa sổ, dùng được với `--hot`; `--size`, `--text-size`, `--language` như 8.13. Còn lại: xem thẳng trong trình soạn thảo, chọn kích thước vừa khít view
- [~] **8.8** Trình kiểm tra: `cargo rustui snapshot --views` in cây view kèm khung, giá trị state và số lần chạy lại `body`; trong test là `app.host.view_tree()`. Còn lại: xem trong app đang chạy, đo thời gian từng `body`
- [x] **8.9** Lỗi biên dịch của `ui!`, `#[view]`, `#[animatable]`, `#[observable]` và `resources!`: mỗi lỗi báo đúng một lần, đúng chỗ, kèm cách sửa: thiếu dấu hai chấm hoặc dấu phẩy, nhãn sai tên, sai thứ tự hoặc không cần, thiếu ngoặc nhọn, thiếu `;`, modifier hay thuộc tính gõ sai, trường không có, giá trị không hiện được thành chữ. Danh sách nhãn của view và modifier ở `rustui-macros/src/check.rs`: view mới có nhãn thì thêm vào đó và dùng thử trong `crates/rustui/tests/labels.rs`, test này bắt được nhãn có trong danh sách mà không chạy (từng có hơn mười cái). Nhãn của view trong app cũng được kiểm tra theo tên và thứ tự của trường. Test: `crates/rustui/tests/mistakes/lib.rs`, thêm một dòng là thêm một lỗi. Không cần chạy trên điện thoại. Giới hạn của Rust: lỗi trong `"{self.x}"` chỉ vào cả chuỗi
- [~] **8.10** Gợi ý code bên trong `ui!` với rust-analyzer, kể cả khi đang gõ dở hoặc có lỗi ở chỗ khác: modifier sau dấu chấm, `.red`, trường của `self` trong action, tên view, `$tên`. Đã thử bằng tay với rust-analyzer 0.3.3162, chưa có test tự động. Còn lại: gợi ý nhãn, gợi ý trong `"{self.}"`, tên modifier hiện dạng `snake_case`, và định dạng code
- [~] **8.11** Xem log và panic của app từ CLI: có `cargo rustui ios --logs`. Còn lại: Android, và giữ ký hiệu để đọc được crash bản release
- [~] **8.12** Màn hình lỗi ở bản debug khi `body` hoặc action panic: có thông báo, file, dòng, nút "Go on" (đi tiếp, giữ state) và "Start again". Với `--hot`, sửa code xong là app đi tiếp ngay. Đã chạy trên iOS simulator; cùng một mã cho Android nhưng chưa chạy lại. Panic ở luồng khác chỉ hiện trong log. Bản release vẫn đóng app như thường
- [x] **8.13** Chạy app không cần cửa sổ: `cargo rustui snapshot` chụp PNG theo nhiều kích thước, sáng/tối, cỡ chữ, ngôn ngữ (`all.png` ghép tất cả); `--do 'tap "Add"; type "Milk"; scroll down'` hoặc `--script file`; `--tree` và `--json` xuất cây trợ năng. In ra đường dẫn của ảnh, trả mã lỗi khi một bước hỏng, nên dùng được trong CI và cho AI tự xem. Chạy trên máy tính, không cần simulator

## 9. Chất lượng, tài liệu và phát hành

- [x] **9.1** GitHub Actions chỉ dựng và đăng trang tài liệu (`.github/workflows/docs.yml`), và chỉ khi `docs/` thay đổi. Đã bỏ phần test và đóng gói cho iOS và Android theo yêu cầu (12/2026): test, clippy và format chạy trên máy trước mỗi lần push, lệnh ở trang [Contributing](docs/src/contributing.md)
- [~] **9.2** Test ảnh: `app.assert_picture("tests/pictures/x.png")` cho người viết app; RustUI có 6 ảnh chuẩn trong `crates/rustui/tests/pictures`. So trung bình từng ô 8 × 8 điểm nên GPU khác nhau không sao, mất một chữ thì báo. `RUSTUI_UPDATE=1 cargo test` để tạo lại. Còn lại: thêm ảnh cho phần còn lại. Ảnh trong `docs/src/pictures` là để xem, không dùng để so
- [ ] **9.3** Test tự động trên simulator và emulator: chạm, cuộn, gõ, quay lại, xoay
- [x] **9.4** API test cho người viết app: `rustui::TestApp` với `tap`, `long_press`, `drag`, `scroll`, `scroll_to`, `type_text`, `go_back`, `find`, `shows`, `wait`, `wait_for`, `screenshot`, `save`, `assert_picture`, và `run` cho kịch bản. Tự cuộn tới dòng chưa có trên màn hình, tự chờ animation. Lỗi in ra những gì đang có trên màn hình. App mẫu dùng sẵn; chạy trên máy tính
- [x] **9.5** Test với dữ liệu ngẫu nhiên, mỗi lần chạy gắn với một con số nên lặp lại được: layout, gõ chữ và chạm (`crates/rustui/tests/fuzz.rs`), code bất kỳ trong `ui!`, `#[view]` và `#[observable]` (`rustui-macros/src/fuzz.rs`), đi lung tung trong showcase (`examples/showcase/tests/random.rs`). Chạy vài giây trong `cargo test`, chạy lâu bằng `RUSTUI_FUZZ=..`. Đã chạy lâu: 30 000 layout, 4 000 lượt gõ, 4 000 lượt chạm, 200 000 đoạn code, 1 200 lượt đi trong showcase. `tests/memory.rs` đếm bộ nhớ: 1 500 vòng dùng app không tăng thêm. Chỉ tính phần core; bộ nhớ GPU và phần iOS chưa đo
- [x] **9.6** Đã đọc lại mọi khối `unsafe` trong `rustui-core`, `rustui`, `rustui-render`, `rustui-shell` và các crate hệ thống; khối nào cũng ghi lý do, và clippy bắt buộc điều đó (`undocumented_unsafe_blocks`, chạy cả cho iOS). Đã sửa: hàm đọc `NSString` từ con trỏ nay là `unsafe` và chịu được null, vài chỗ gửi lệnh tới null (bản debug sẽ dừng app), `ui_kit::keep` giữ được nhiều delegate, theo dõi trình phát phim nếu bị gọi ở luồng khác, tọa độ bản đồ không phải số. Phần Android chỉ đọc, chưa chạy
- [x] **9.7** File giấy phép MIT và Apache-2.0, kèm giấy phép font Inter
- [~] **9.8** Mọi hàm, phương thức, struct và trait dành cho người viết app có lời giải thích, nhiều chỗ kèm ví dụ một dòng; trang đầu ở `crates/rustui/src/lib.rs`; `cargo doc` không còn cảnh báo. [docs/src/components.md](docs/src/components.md) có ảnh sáng và tối của 23 thành phần, vẽ lại bằng `cargo run -p guide-check --example pictures`. Còn lại: giá trị của enum và hằng số cùng tên (`.leading`, `.red`) chưa có lời riêng; `scene`, `editing`, `host` là phần nối với hệ thống nên chưa viết đủ
- [x] **9.9** [Trang tài liệu](https://chillcrabltd.github.io/rust-ui/) bằng tiếng Anh đơn giản: bắt đầu (có bản tiếng Việt), state, layout, danh sách và điều hướng, chữ và nhập liệu, tài nguyên và ngôn ngữ, animation và cử chỉ, mạng và lưu trữ, test, phát hành; gọi iOS ở [docs/src/native.md](docs/src/native.md). Mọi đoạn code được biên dịch và chạy thử trong `cargo test` (`docs/check`), trừ `docs/src/native.md` vì cần UIKit
- [x] **9.10** [Bảng đối chiếu SwiftUI ↔ RustUI](docs/src/swiftui.md) theo chủ đề: giống, khác, chưa có và lý do. Test kiểm tra tên ghi là giống thì phải có trong code, tên ghi là chưa có thì phải không có
- [x] **9.11** Ba app mẫu trong `examples`: [notes](examples/notes) (mỗi ghi chú một file, tìm, vuốt, tự lưu), [news](examples/news) (Wikipedia, ảnh, lỗi, mất mạng) và [chat](examples/chat) (5 000 tin, bắt đầu từ cuối, bàn phím, trả lời giả lập). Có sáng và tối, tiếng Anh và tiếng Việt, icon, test. Đã chạy cả ba trên simulator iPhone Duo; cỡ iPad mới xem bằng Snapshot; chưa chạy trên Android, nơi `news` chưa tải được gì (5.26)
- [x] **9.12** [Changelog](docs/src/changelog.md); cách đánh số phiên bản và phiên bản Rust tối thiểu ở [Contributing](docs/src/contributing.md). Tối thiểu là Rust 1.96, do `parley` 0.14; đã thử `cargo check --all-targets` bằng 1.96. Bản đó không được chạy thường xuyên, chỉ có clippy báo khi dùng hàm mới hơn của thư viện chuẩn
- [~] **9.13** Đưa lên crates.io. Manifest đã sẵn sàng, `cargo package` chạy được cho cả 12 crate theo đúng thứ tự. **Cần quyết định tên:** `rustui` trên crates.io là của một dự án khác (giao diện dòng lệnh), `rust-ui` cũng đã có người dùng; đã thử đóng gói với tên tạm `rustui-kit` (còn trống) mà `[lib] name = "rustui"` giữ nguyên thì mọi thứ chạy. Đã rà tên: màu nền và màu phủ gọi như của Apple, `rustui::views`, tab chọn theo giá trị bất kỳ, xem CHANGELOG. Còn lại: rà lần cuối trước 1.0, và `cargo rustui new` lấy RustUI từ crates.io thay vì git
- [ ] **9.14** Đưa một app viết bằng RustUI lên App Store và Google Play
- [~] **9.15** Những thứ SwiftUI hay dùng mà trước đây chưa có: `.zIndex`, `.safeAreaPadding`, `.safeAreaInset` cho cạnh trái và phải, `.redacted`, `.privacySensitive`, `.listRowSpacing`, `.listSectionSpacing`, `.scrollContentBackground`, `.scrollClipDisabled`, `.onScrollGeometryChange`, `.onScrollPhaseChange`, gradient trên chữ và icon, `Color.gradient`, `#[layout]` để `Layout` tự viết nhận view trong ngoặc nhọn, `.presentationBackground`, `.presentationCornerRadius`, `.renderingMode`, `.interpolation`. Đo theo SwiftUI trên iPhone Duo và so ảnh với app SwiftUI tương ứng; mỗi thứ có trong showcase. Chưa chạy trên Android. Còn lại trong [bảng đối chiếu](docs/src/swiftui.md): `MeshGradient`, `.inspector`

## Nên làm trước

1. **1.1 → 1.3:** chạy trên máy thật để kiểm tra Vulkan và đo tốc độ của kính.
2. **1.14 → 2.1:** gõ tiếng Việt trên Android. iOS đã xong; Android còn dùng `NativeActivity` nên chưa có bộ gõ đầy đủ.
