<p align="center">
  <img src="docs/images/banner.svg" width="100%" alt="TurboFiles — Your files. At turbo speed.">
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>Tiếng Việt</strong>
</p>

<p align="center">
  <img src="docs/images/badges.svg" width="506" alt="v1.5.0 · Windows x64 · Rust · 1.71 MiB">
</p>

<p align="center">
  <a href="https://github.com/phuongnt/TurboFiles/releases/download/v1.5.0/TurboFiles.exe"><img src="docs/images/download.svg" width="270" alt="Tải TurboFiles.exe"></a>
</p>

**TurboFiles** là trình quản lý tệp cho Windows viết bằng Rust và Win32. Bạn có thể mở thư mục nguồn và đích trong hai thẻ, gõ vài chữ để chọn nhanh tệp và dùng TortoiseGit ngay trong danh sách.

[Thông tin phát hành và SHA-256](https://github.com/phuongnt/TurboFiles/releases/tag/v1.5.0) · [Phím tắt](#phím-tắt) · [Hiệu năng](#hiệu-năng) · [Biên dịch](#biên-dịch)

![TurboFiles ở chế độ sáng với hai thẻ, ba thư mục ghim và hai mục đang chọn](docs/images/light.png)

## Bắt đầu

1. [Tải TurboFiles.exe cho Windows x64](https://github.com/phuongnt/TurboFiles/releases/download/v1.5.0/TurboFiles.exe). Đăng nhập bằng tài khoản GitHub có quyền truy cập kho riêng tư này.
2. Mở trực tiếp tệp EXE. Ứng dụng không cần cài đặt, .NET hay WSL và giữ nguyên Windows Explorer.
3. Mở một thư mục và nhấn **+** cạnh **Truy cập nhanh** để ghim. Nhấp chuột giữa vào thư mục khác để mở trong thẻ mới.

Tiếng Anh là ngôn ngữ mặc định lần đầu. Dùng **EN / VI** để đổi ngôn ngữ và nút mặt trăng hoặc mặt trời để đổi giao diện. Các tùy chọn và thư mục ghim được lưu tại `%LOCALAPPDATA%\TurboFiles`. Nếu thiếu tệp cấu hình tương ứng, ứng dụng sẽ nhập thiết lập cũ từ Rattle Files. Khi thoát bình thường, TurboFiles lưu đường dẫn, bộ lọc, thứ tự sắp xếp và vị trí cuộn của từng thẻ vào `tabs.txt`. Mở ứng dụng không kèm tham số để khôi phục. Tắt tùy chọn này trong Cài đặt để xóa phiên đã lưu.

## Điểm mới của v1.5.0

Vào **Cài đặt → Tính năng** để bật hoặc tắt riêng từng nhóm. Mặc định bật cả sáu nhóm. Developer Mode vẫn tắt và có công tắc riêng. Cấu hình, thư mục gần đây, nhóm yêu thích và workspace nằm trong `%LOCALAPPDATA%\TurboFiles\features.json`.

![Sáu công tắc trong Settings](docs/images/features.png)

| Nhóm | Cách dùng |
| --- | --- |
| Tìm kiếm nhanh | **Ctrl+F** lọc thư mục hiện tại. **Ctrl+E** tìm cả thư mục con. Thử `tbf ext:rs !target !.git`, `size:>100MB`, `modified:today` hoặc `type:folder`. Tên khớp theo thứ tự chữ cái nhập vào. Kết quả trả theo đợt, tối đa 5.000 mục. Enter mở thư mục hoặc định vị tệp. Esc hủy tìm. |
| Điều hướng thông minh | **Ctrl+K** tìm trong thẻ đang mở, mục ghim, nhóm yêu thích, vị trí và lịch sử. **Ctrl+H** hiện tối đa 100 thư mục gần đây. Dùng Yêu thích để thêm thư mục vào nhóm. Alt+←/→/↑ để lùi, tiến hoặc lên một cấp. Ctrl+N mở thêm cửa sổ. Ctrl+Shift+W nhân đôi bố cục cửa sổ. |
| Quản lý truyền tệp | **Ctrl+J** mở hàng đợi sao chép và di chuyển. Xem tiến độ, tốc độ, thời gian ước tính, tạm dừng, tiếp tục hoặc hủy. Khi trùng tên có thể bỏ qua, giữ cả hai hoặc thay thế kèm bản dự phòng. Sao chép cùng thư mục tự thêm số. |
| Không gian làm việc | Lưu nhóm thẻ theo tên, gồm đường dẫn, bộ lọc, thứ tự sắp xếp, ghim, vị trí cuộn và hai ngăn. Lưu cùng tên sẽ cập nhật cấu hình. Xuất bố cục hiện tại ra tệp JSON mới hoặc mở tệp JSON đáng tin cậy bằng đường dẫn. Chỉ tải các ngăn đang hiển thị. |
| Giao diện nâng cao | Vào **Tùy chỉnh danh sách** để chọn chiều cao hàng, cỡ chữ, màu nhấn và cột loại, đuôi tệp, ngày tạo. Kéo đường phân cách để chỉnh độ rộng trong chế độ một ngăn. Di chuột xem đường dẫn, xem chữ khớp và tổng dung lượng tệp đã chọn. Khởi động lại để áp dụng DPI. |
| Tối ưu hiệu năng | Tái sử dụng bộ đệm vẽ, giới hạn bộ nhớ đệm biểu tượng và Git, hủy lần quét cũ, cập nhật từng mục khi ổ đĩa hỗ trợ và giảm tần suất kiểm tra cửa sổ nền. Không lập chỉ mục thường trực. |

![Tìm kiếm trong dự án Rust mẫu](docs/images/search.png)

![Hàng thu gọn và ba cột bổ sung](docs/images/compact.png)

**An toàn dữ liệu.** Khi di chuyển khác ổ, ứng dụng sao chép tạm, kiểm tra thông tin nguồn rồi mới xóa từng mục còn khớp. Sau khi hủy, hãy kiểm tra cả nguồn lẫn đích vì một số mục có thể đã chuyển xong. Replace giữ mục đích cũ bằng hậu tố đánh số `(previous 1)`. Ctrl+Z không hỗ trợ di chuyển khác ổ hoặc thay thế. Cần đủ dung lượng cho bản sao tạm và bản dự phòng.

## Developer Edition

**Developer Mode mặc định tắt.** Nhấn Ctrl+, để mở Cài đặt và bật **Chế độ lập trình viên**. Ứng dụng lưu lựa chọn trên máy. Khi tắt, ứng dụng ẩn các công cụ lập trình, ngừng lên lịch kiểm tra Git và hỏi xác nhận trước khi đóng các terminal đang mở.

![CMD tích hợp trong thư mục Git](docs/images/terminal.png)

| [Cài đặt](docs/images/settings.png) | [Command Palette](docs/images/palette.png) |
| --- | --- |
| ![Công tắc Developer Mode](docs/images/settings.png) | ![Lọc các lệnh Git](docs/images/palette.png) |

### Command Palette

Nhấn **Ctrl+Shift+P** hoặc bấm **>_** cạnh tên nhánh. Gõ một số ký tự theo thứ tự, dùng ↑ và ↓ để chọn, Enter để chạy và Esc để đóng. Danh sách hiển thị phím tắt và ưu tiên lệnh gần đây. Khi bật Developer Mode, dùng Ctrl+Alt+P để ghim thẻ. Khi tắt, Ctrl+Shift+P vẫn ghim thẻ như trước.

### Git

Cài Git for Windows và thêm vào PATH. Mở dự án tin cậy, bấm tên nhánh để xem trạng thái hoặc tìm Git trong bảng lệnh. Chọn tệp để stage hoặc unstage. Commit áp dụng cho toàn bộ nội dung đã stage. Pull chỉ cho phép fast-forward. Push dùng upstream đã cấu hình. Kiểm tra hộp thoại xác nhận trước khi thực hiện. History hiển thị 150 commit gần nhất. Có thể mở origin chuẩn của github.com trên trình duyệt. Cần cấu hình xác thực Git trước vì ứng dụng tắt lời nhắc tương tác.

[Ảnh Git](docs/images/git.png) · Ứng dụng kiểm tra Git ở luồng nền khi chuyển thư mục, làm mới, phát hiện thay đổi và định kỳ khoảng 12 giây. **M** đã sửa, **A** đã thêm, **D** đã xóa, **U** chưa theo dõi, **!** xung đột, **·** bị bỏ qua. Xem đường dẫn đã xóa trong Status. Thư mục tổng hợp thay đổi bên trong. Menu Shell vẫn hỗ trợ TortoiseGit.

### Terminal tích hợp

Nhấn **Ctrl + phím dấu huyền** để mở hoặc ẩn. Tạo tối đa tám phiên PowerShell, CMD hoặc Git Bash cài ở vị trí chuẩn. Kéo cạnh trên để đổi chiều cao, bấm Max để phóng lớn, Tabs để tìm phiên. Khi bảng đang hiện, Follow chuyển sang phiên đã mở cho thư mục đích hoặc tạo phiên mới. Ứng dụng không gửi lệnh đổi thư mục vào tiến trình đang chạy.

ConPTY hỗ trợ Unicode và màu ANSI. Cuộn bằng chuột, kéo chọn văn bản, dùng Ctrl+Shift+C để sao chép vùng chọn hoặc màn hình hiện tại. Ctrl+Shift+V để dán. Ctrl+C ngắt lệnh. Ẩn bảng vẫn giữ phiên. Đóng thẻ terminal sẽ dừng shell.

### So sánh tệp

Chọn hai tệp hoặc mỗi ngăn một tệp. Nhấn **Ctrl+Shift+F**, chọn Compare trong bảng lệnh hoặc nhấp phải vào hai tệp. Giao diện chỉ đọc hỗ trợ văn bản UTF-8 tối đa 4 MiB và 100.000 dòng mỗi tệp. Hai bên cuộn đồng bộ. Dùng ← và → để cuộn ngang, F3 và Shift+F3 để chuyển giữa các thay đổi, Ignore whitespace để bỏ qua khoảng trắng. Có thể mở WinMerge và Beyond Compare 4/5 khi cài trong Program Files.

![So sánh hai tệp mã nguồn](docs/images/compare.png)

### Lệnh tùy chỉnh

Vào **Cài đặt → Lệnh tùy chỉnh** để thêm, sửa, xóa, nhập hoặc xuất. Nhập theo mẫu `Tên | Phím tắt | Chương trình và tham số`. Có thể bỏ trống phím tắt hoặc dùng Ctrl+Alt và một chữ cái hoặc chữ số, trừ P. Không dùng chuỗi lệnh nối bằng pipe. Mở qua bảng lệnh, phím tắt hoặc mục Lệnh Developer trong menu chuột phải. Kiểm tra lệnh PowerShell trước khi xác nhận.

| Biến | Giá trị |
| --- | --- |
| `{file}` / `{files}` | Đường dẫn đầu tiên / từng đường dẫn đã chọn dưới dạng tham số riêng |
| `{folder}` / `{repo}` | Thư mục hiện tại / gốc Git |
| `{name}` / `{ext}` | Tên tệp gồm phần mở rộng / phần mở rộng không có dấu chấm |

[Ảnh quản lý lệnh](docs/images/custom.png) · [JSON mẫu](docs/commands.example.json)

Nhập JSON sẽ bổ sung lệnh có tên và phím tắt duy nhất. Xuất JSON cần đường dẫn tệp mới. Lệnh, lịch sử gần đây và Follow được lưu trong `%LOCALAPPDATA%\TurboFiles\developer.json`. Chỉ nhập lệnh tin cậy. Các công cụ Developer hiện dùng nhãn tiếng Anh.

## Thao tác với tệp

- **Chọn nhanh hoặc lọc tên.** Khi danh sách có tiêu điểm, nhấn `P` để chọn tên bắt đầu bằng P. Nhấn tiếp để chuyển qua các mục phù hợp hoặc gõ nhanh `Par` để tìm Partner. Sau một giây ngừng gõ, ứng dụng bắt đầu lượt tìm mới. Nhấn Enter để mở hoặc Ctrl+F để lọc thư mục hiện tại.
- **Chọn nhiều mục.** Bấm nút cạnh Sao chép đường dẫn để hiện ô chọn mặc định ẩn. Dùng ô chọn, Ctrl+nhấp, Shift+nhấp hoặc kéo chuột dọc cột ô chọn. Ctrl+A chọn tất cả mục khớp bộ lọc, kể cả mục ngoài màn hình. Những mục không còn khớp sẽ được bỏ chọn.
- **Thao tác giữa các thẻ.** Mỗi thẻ có lịch sử, lựa chọn, bộ lọc và thứ tự sắp xếp riêng. Sao chép hoặc cắt một nhóm, chuyển thẻ rồi dán. Thanh trạng thái hiển thị số lượng đã chọn.
- **Mở menu Windows.** Nhấp phải vào nhóm đã chọn hoặc vùng trống để hiện menu Shell cổ điển. TortoiseGit, 7-Zip và các tiện ích tương thích tự quyết định lệnh nào phù hợp. Shift+nhấp phải để xem lệnh mở rộng. Tiện ích chạy trong tiến trình riêng với quyền người dùng của bạn. Chỉ sử dụng tiện ích đáng tin cậy.
- **Kiểm tra trước khi xóa.** Xem đường dẫn và cuộn qua danh sách nếu có nhiều mục. Hộp thoại TurboFiles chọn sẵn nút Hủy. Một số ổ đĩa và lệnh Shell có thể bỏ qua Thùng rác. Hãy đọc kỹ cảnh báo của Windows.

### Thẻ và điều hướng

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

Ảnh do chính TurboFiles v1.5.0 kết xuất với thư mục mẫu. Ảnh chỉ gồm vùng nội dung, không có thanh tiêu đề Windows.

## Phím tắt

| Phím | Chức năng |
| --- | --- |
| F6 / Tab | Bật hoặc tắt hai ngăn / chuyển ngăn |
| Ctrl+Shift+D / Ctrl+Shift+P (mặc định) | Nhân đôi / ghim hoặc bỏ ghim thẻ |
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

![Đo ba cấu hình trên cùng máy](docs/images/benchmark.png)

| Một ngăn | v1.4.0 | v1.5.0 mặc định | v1.5.0 Developer |
| --- | ---: | ---: | ---: |
| System32 · 5,127 | 8.70 ms | 9.15 ms | 8.40 ms |
| 50,000 | 39.43 ms | 38.60 ms | 39.53 ms |
| 100,000 | 67.07 ms | 67.31 ms | 67.33 ms |
| 100,000 · p95 | 80.51 ms | 71.83 ms | 78.39 ms |
| RAM · System32 | 17.11 MiB | 16.99 MiB | 17.04 MiB |
| RAM · 50,000 | 26.29 MiB | 25.99 MiB | 26.32 MiB |
| RAM · 100,000 | 35.66 MiB | 35.49 MiB | 35.89 MiB |
| CPU · nhàn rỗi · 100,000 | 0.10% | 0.00% | 0.10% |

Hai bộ dữ liệu lớn dùng tệp .txt rỗng. P95 lấy mẫu thứ 57 trong 60 lượt xếp từ nhanh đến chậm.

![Thư mục 100.000 tệp](docs/images/large.png)

[Thời gian từng lượt](docs/benchmark.csv) · [Mẫu CPU và RAM](docs/idle.csv)

Đo lại cả hai EXE phát hành trên cùng máy Windows x64, Intel Core i3-10105. Mỗi trung vị dùng 60 lượt qua sáu lần khởi chạy luân phiên cho từng cấu hình. Loại lượt làm nóng số 0. Phép đo gồm đọc danh sách, sắp xếp, lọc và vẽ hàng hiển thị vào bộ đệm 1160 × 660. Không tính khởi động, độ trễ màn hình và đọc nội dung tệp. Cả ba thư mục đo đều không chứa Git. Terminal đóng. Cấu hình Developer đo chi phí của giao diện đã bật, chưa tính tác vụ Git nền.

RAM là một mẫu bộ nhớ thường trú cho mỗi cấu hình sau 4 giây ổn định và 15 giây nhàn rỗi. CPU được tính theo một lõi, không bao gồm tiến trình con. Mẫu 0 chỉ cho biết bộ đếm không tăng trong khoảng đo. Chênh lệch nhỏ có thể do tải hệ thống hoặc bộ nhớ đệm.

Chạy `TurboFiles.exe --bench` từ thư mục tạm. Lệnh ghi đè `rust.csv`, `light.bmp` và `dark.bmp`. Đặt `$env:TF_BENCH_DIR` thành đường dẫn tuyệt đối để thay System32. Thêm `--large-preview` để chụp thư mục đo. Khi bật Developer Mode, dùng `--palette-preview`, `--terminal-preview`, `--custom-preview` hoặc `--compare-preview` với hai tệp mẫu before.rs và after.rs.

## Biên dịch

Dùng Windows x64, Rust stable cho MSVC, Visual Studio C++ Build Tools và Windows SDK 10 hoặc 11. Chạy tại thư mục gốc của dự án để Cargo đọc `.cargo/config.toml`.

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\TurboFiles.exe
```

Các bài thử bổ sung còn kiểm tra ConPTY, PowerShell và Git với repo tạm cục bộ. Chạy `cargo test --release --locked -- --include-ignored` để kiểm tra cả Shell. Các bài thử bổ sung sẽ tải tiện ích đã cài đặt, mở rồi đóng menu Windows, đưa một tệp thử vào Thùng rác rồi khôi phục.

## Giới hạn hiện tại

Trình quản lý không sao chép liên kết hoặc junction. Khi tắt quản lý truyền tệp, chế độ cũ bỏ qua mục trùng tên và không hỗ trợ di chuyển khác ổ. Một số nhãn mới vẫn hiển thị bằng tiếng Anh. Nhấn F5 nếu ổ đĩa không hỗ trợ thông báo thay đổi. Một số tiện ích chỉ hỗ trợ menu Windows 11 mới hoặc yêu cầu dịch vụ riêng của Explorer có thể không hoạt động. Các điều khiển GDI tự vẽ có thể khác điều khiển chuẩn về hỗ trợ trình đọc màn hình và tỷ lệ DPI.
