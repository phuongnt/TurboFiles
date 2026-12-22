<p align="center">
  <img src="docs/images/banner.svg" width="100%" alt="TurboFiles — Your files. At turbo speed.">
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>Tiếng Việt</strong>
</p>

<p align="center">
  <img src="docs/images/badges.svg" width="506" alt="v1.2.0 · Windows x64 · Rust · 875 KiB">
</p>

<p align="center">
  <a href="https://github.com/phuongnt/TurboFiles/releases/download/v1.2.0/TurboFiles.exe"><img src="docs/images/download.svg" width="270" alt="Tải TurboFiles.exe"></a>
</p>

**TurboFiles** là trình quản lý tệp cho Windows viết bằng Rust và Win32. Bạn có thể mở thư mục nguồn và đích trong hai thẻ, gõ vài chữ để chọn nhanh tệp và dùng TortoiseGit ngay trong danh sách.

[Thông tin phát hành và SHA-256](https://github.com/phuongnt/TurboFiles/releases/tag/v1.2.0) · [Phím tắt](#phím-tắt) · [Hiệu năng](#hiệu-năng) · [Biên dịch](#biên-dịch)

![TurboFiles ở chế độ sáng với hai thẻ, ba thư mục ghim và hai mục đang chọn](docs/images/light.png)

## Bắt đầu

1. [Tải TurboFiles.exe cho Windows x64](https://github.com/phuongnt/TurboFiles/releases/download/v1.2.0/TurboFiles.exe). Đăng nhập bằng tài khoản GitHub có quyền truy cập kho riêng tư này.
2. Mở trực tiếp tệp EXE. Ứng dụng không cần cài đặt, .NET hay WSL và giữ nguyên Windows Explorer.
3. Mở một thư mục và nhấn **+** cạnh **Truy cập nhanh** để ghim. Nhấp chuột giữa vào thư mục khác để mở trong thẻ mới.

Tiếng Anh là ngôn ngữ mặc định lần đầu. Dùng **EN / VI** để đổi ngôn ngữ và nút mặt trăng hoặc mặt trời để đổi giao diện. Các tùy chọn và thư mục ghim được lưu tại `%LOCALAPPDATA%\TurboFiles`. Nếu thiếu tệp cấu hình tương ứng, ứng dụng sẽ nhập thiết lập cũ từ Rattle Files. Khi thoát bình thường, TurboFiles lưu đường dẫn, bộ lọc, thứ tự sắp xếp và vị trí cuộn của từng thẻ vào `tabs.txt`. Mở ứng dụng không kèm tham số để khôi phục. Tắt tùy chọn này trong Cài đặt để xóa phiên đã lưu.

## Thao tác với tệp

- **Chọn nhanh hoặc lọc tên.** Khi danh sách có tiêu điểm, nhấn `P` để chọn tên bắt đầu bằng P. Nhấn tiếp để chuyển qua các mục phù hợp hoặc gõ nhanh `Par` để tìm Partner. Sau một giây ngừng gõ, ứng dụng bắt đầu lượt tìm mới. Nhấn Enter để mở hoặc Ctrl+F để lọc thư mục hiện tại.
- **Chọn nhiều mục.** Dùng ô chọn, Ctrl+nhấp, Shift+nhấp hoặc kéo chuột dọc cột ô chọn. Ctrl+A chọn tất cả mục khớp bộ lọc, kể cả mục ngoài màn hình. Những mục không còn khớp sẽ được bỏ chọn.
- **Thao tác giữa các thẻ.** Mỗi thẻ có lịch sử, lựa chọn, bộ lọc và thứ tự sắp xếp riêng. Sao chép hoặc cắt một nhóm, chuyển thẻ rồi dán. Thanh trạng thái hiển thị số lượng đã chọn.
- **Mở menu Windows.** Nhấp phải vào nhóm đã chọn hoặc vùng trống để hiện menu Shell cổ điển. TortoiseGit, 7-Zip và các tiện ích tương thích tự quyết định lệnh nào phù hợp. Shift+nhấp phải để xem lệnh mở rộng. Tiện ích chạy trong tiến trình riêng với quyền người dùng của bạn. Chỉ sử dụng tiện ích đáng tin cậy.
- **Kiểm tra trước khi xóa.** Xem đường dẫn và cuộn qua danh sách nếu có nhiều mục. Hộp thoại TurboFiles chọn sẵn nút Hủy. Một số ổ đĩa và lệnh Shell có thể bỏ qua Thùng rác. Hãy đọc kỹ cảnh báo của Windows.

### Điểm mới trong v1.2.0

![Hai ngăn hiển thị Showcase và Exports](docs/images/dual.png)

- **Hai ngăn.** F6 ghép thẻ hiện tại với thẻ kế tiếp hoặc tạo thêm một thẻ nếu cần. Nhấp vào từng ngăn hoặc nhấn Tab để chuyển. Hai ngăn cuộn độc lập. Kéo để sao chép, giữ Shift khi kéo để di chuyển.
- **Quản lý thẻ.** Kéo thẻ lên thẻ khác để đổi thứ tự. Nhấp phải để nhân đôi, ghim hoặc bỏ ghim. Thẻ ghim được bảo vệ khỏi thao tác đóng nhầm và được lưu khi bật khôi phục phiên.
- **Đường dẫn và điều hướng.** Sao chép mỗi đường dẫn đã chọn thành một dòng văn bản. Khi không chọn mục nào, ứng dụng sao chép đường dẫn thư mục hiện tại. Mở Windows Terminal tại thư mục hiện tại, dùng Windows PowerShell nếu cần. Dùng hai nút hông chuột để lùi hoặc tiến.
- **Đổi tên hàng loạt.** Chọn nhiều mục rồi nhấn F2. Dùng `{name}` cho tên gốc và `{n}` để đánh số theo thứ tự danh sách. Ví dụ, `Trip-{n}` tạo `Trip-01.jpg`, `Trip-02.png` và giữ phần mở rộng. Ứng dụng kiểm tra trùng tên trước khi thực hiện. Lỗi giữa chừng có thể khiến một phần tệp đã đổi tên. Ctrl+Z hoàn tác các mục đã ghi nhận.
- **Dung lượng ổ đĩa.** Thanh bên hiển thị số GiB còn trống và thanh dung lượng đã dùng của ổ cố định. Dữ liệu cập nhật nền mỗi phút hoặc khi nhấn F5.

### Tích hợp Windows và cài đặt

- **Tích hợp Windows.** Sao chép, cắt và dán tệp giữa TurboFiles và Explorer. Kéo tên hoặc biểu tượng vào thư mục, thẻ hoặc ứng dụng tương thích. Thả vào TurboFiles mặc định sẽ sao chép. Giữ Shift khi kéo trong TurboFiles để di chuyển.
- **Điều hướng.** Nhấp vào từng phần của đường dẫn hoặc nhấn Ctrl+L để sửa. Thư mục hiện tại tự làm mới trên ổ đĩa có hỗ trợ. Biểu tượng Windows được tải ở luồng nền và lưu đệm.
- **Hoàn tác.** Ctrl+Z hỗ trợ tối đa 32 thao tác tích hợp gần nhất trong phiên, gồm đổi tên, tạo thư mục, sao chép, di chuyển và khôi phục mục xác minh được trong Thùng rác. Dữ liệu đã thay đổi hoặc trùng đường dẫn có thể chặn hoàn tác. Lịch sử này không bao gồm lệnh của tiện ích Shell và thao tác thả do ứng dụng khác xử lý.
- **[Cài đặt](docs/images/settings.png)** cho phép tùy chỉnh khôi phục thẻ, tự làm mới, biểu tượng, đường dẫn, mục ẩn, giao diện và ngôn ngữ.

### Ảnh giao diện

| Chế độ tối · Tiếng Anh | Xác nhận xóa nhiều mục · Tiếng Việt |
| --- | --- |
| [![Chế độ tối và các thư mục đã ghim](docs/images/dark.png)](docs/images/dark.png) | [![Hộp thoại xác nhận với ba thư mục](docs/images/selection.png)](docs/images/selection.png) |

[Xem xác nhận xóa một thư mục](docs/images/recycle.png) · [Logo ứng dụng](docs/images/logo.svg)

Ảnh do chính TurboFiles v1.2.0 kết xuất với thư mục mẫu. Ảnh chỉ gồm vùng nội dung, không có thanh tiêu đề Windows.

## Phím tắt

| Phím | Chức năng |
| --- | --- |
| F6 / Tab | Bật hoặc tắt hai ngăn / chuyển ngăn |
| Ctrl+Shift+D / Ctrl+Shift+P | Nhân đôi / ghim hoặc bỏ ghim thẻ |
| Ctrl+Shift+C | Sao chép đường dẫn dạng văn bản |
| Ctrl + phím dấu huyền | Mở Terminal |
| Ctrl+T / Ctrl+W | Mở thẻ / đóng thẻ hoặc cửa sổ cuối |
| Ctrl+Tab / Ctrl+Shift+Tab | Thẻ tiếp theo / trước đó |
| Ctrl+Enter | Mở thư mục đã chọn trong thẻ mới |
| Ctrl+L / Ctrl+F | Nhập đường dẫn / lọc tên |
| Backspace / F5 | Lên thư mục cha / quét lại |
| Ctrl+A / Esc | Chọn tất cả mục phù hợp / bỏ chọn |
| Shift+↑ / Shift+↓ | Mở rộng vùng chọn |
| Ctrl+C / Ctrl+X / Ctrl+V | Sao chép / cắt / dán qua Windows |
| Ctrl+Shift+T | Mở lại thẻ vừa đóng |
| Ctrl+Z | Hoàn tác thao tác tệp được hỗ trợ |
| Ctrl+, | Mở Cài đặt |
| Ctrl+Shift+N / F2 | Tạo thư mục / đổi tên một hoặc nhiều mục |
| Delete | Kiểm tra lựa chọn trước khi chuyển vào Thùng rác |

Phím tắt thao tác tệp có hiệu lực khi danh sách có tiêu điểm. Trong ô nhập, Ctrl+A chọn văn bản.

## Hiệu năng

![So sánh hai phiên bản](docs/images/benchmark.png)

| Một ngăn | v1.1.0 | v1.2.0 | Mức giảm |
| --- | ---: | ---: | ---: |
| System32, 5.127 mục | 9,47 ms | 8,87 ms | 6,3% |
| 50.000 tệp văn bản trống | 51,44 ms | 41,52 ms | 19,3% |
| RAM khi nhàn rỗi với 50.000 tệp | 29,43 MiB | 26,06 MiB | 11,5% |

![TurboFiles hiển thị thư mục 50.000 tệp](docs/images/large.png)

[Thời gian từng lượt](docs/benchmark.csv) · [Số liệu RAM và CPU](docs/idle.csv)

Đo trên Windows x64, Intel Core i3-10105. Mỗi kết quả là trung vị 40 lượt qua bốn lần khởi chạy cho mỗi phiên bản, chạy xen kẽ và bỏ lượt làm nóng số 0. Thời gian gồm đọc danh sách, sắp xếp, lọc và vẽ các hàng đang hiển thị lên bộ đệm 1160 × 660. Phép đo loại trừ khởi động, trình bày lên màn hình và mở nội dung tệp. System32 dùng EXE v1.1.0 gốc. Với 50.000 tệp, bản v1.1.0 được biên dịch từ 5a1be24 và chỉ sửa thư mục đo để đọc TF_BENCH_DIR.

Đo hai EXE phát hành cùng thư mục, chờ bốn giây rồi quan sát trong 12 giây. Bộ đếm không ghi nhận thêm thời gian CPU ở cả hai bản trong khoảng này. RAM là một mẫu bộ nhớ thường trú của tiến trình cho mỗi trường hợp. Kết quả phụ thuộc tải hệ thống và bộ nhớ đệm.

Chạy `TurboFiles.exe --bench` từ thư mục tạm trống. Lệnh tạo hoặc ghi đè `rust.csv`, `light.bmp` và `dark.bmp`. Đặt `$env:TF_BENCH_DIR` thành đường dẫn tuyệt đối để thay System32. Thêm `--large-preview` để chụp thư mục đo, `--dual-preview` để chụp hai ngăn với thư mục mẫu có Exports hoặc `--notice-preview` để chụp xác nhận xóa.

## Biên dịch

Dùng Windows x64, Rust stable cho MSVC, Visual Studio C++ Build Tools và Windows SDK 10 hoặc 11. Chạy tại thư mục gốc của dự án để Cargo đọc `.cargo/config.toml`.

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\TurboFiles.exe
```

Chạy `cargo test --release --locked -- --include-ignored` để kiểm tra cả Shell. Các bài thử bổ sung sẽ tải tiện ích đã cài đặt, mở rồi đóng menu Windows, đưa một tệp thử vào Thùng rác rồi khôi phục.

## Giới hạn hiện tại

Chức năng sao chép tích hợp bỏ qua mục trùng tên, chưa hỗ trợ di chuyển khác ổ hoặc sao chép liên kết. Nếu có lỗi, thư mục đích có thể đã được sao chép một phần. Nhấn F5 nếu ổ đĩa không hỗ trợ thông báo thay đổi. Một số tiện ích chỉ hỗ trợ menu Windows 11 mới hoặc yêu cầu dịch vụ riêng của Explorer có thể không hoạt động. Các điều khiển GDI tự vẽ có thể khác điều khiển chuẩn về hỗ trợ trình đọc màn hình và tỷ lệ DPI.
