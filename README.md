# TurboFiles • Rust / Windows x64

Native Windows file manager built with Rust and Win32. Features include tabs, Quick Access, multi-selection, type-to-select, Shell extensions and English and Vietnamese interfaces. English is the default.

## Sử dụng

Sau khi [biên dịch](#build), chạy `target\release\TurboFiles.exe`. Bạn có thể truyền đường dẫn thư mục làm đối số đầu tiên. Nút EN/VI đổi ngôn ngữ, mặt trăng hoặc mặt trời đổi giao diện. Nhấp tiêu đề cột để sắp xếp, nhấp đúp để mở. F5 quét lại khi thư mục bị thay đổi từ bên ngoài. Bộ lọc dùng ảnh chụp gần nhất của thư mục và không quét lại ổ đĩa khi nhập.

- Ctrl+L nhập đường dẫn, Ctrl+F lọc tên, Backspace lên thư mục cha.
- Ctrl+T mở thẻ, Ctrl+W đóng, Ctrl+Tab hoặc Ctrl+Shift+Tab chuyển thẻ. Ctrl+Enter hoặc nút chuột giữa mở thư mục trong thẻ mới.
- Ctrl+Shift+N tạo thư mục, F2 đổi tên, Esc hủy, Delete yêu cầu Windows đưa vào Thùng rác. Đọc kỹ cảnh báo Windows ở ổ không hỗ trợ khôi phục.
- Ctrl+C/X/V sao chép, cắt và dán bên trong ứng dụng. Các phím thao tác tệp dùng khi danh sách có tiêu điểm.
- Ctrl+A hoặc ô ở đầu cột Tên chọn tất cả mục khớp bộ lọc, kể cả hàng ngoài màn hình. Nhấp ô đầu dòng hoặc Ctrl+nhấp để thêm hay bỏ từng mục. Shift+nhấp, Shift+phím mũi tên hoặc kéo dọc các hàng để chọn một dải. Esc bỏ chọn. Trong ô nhập, Ctrl+A chọn văn bản.
- Chuột phải trên mục đang chọn giữ cả nhóm. Dùng Ctrl+C/X/V hoặc Delete cho nhóm tệp và thư mục. Khi trùng tên, ứng dụng bỏ qua mục đó và tiếp tục, sau đó báo lỗi. Chỉ đổi tên từng mục. Mỗi thẻ giữ lựa chọn riêng. Mục không còn khớp bộ lọc sẽ bị bỏ chọn.
- Không ghi đè, không di chuyển khác ổ và không sao chép liên kết. Nếu thao tác lỗi giữa chừng, một số mục có thể đã được chép. Không khôi phục thẻ sau khi thoát.
- Sắp xếp theo khóa Unicode chữ thường thay vì quy tắc vùng của .NET. Điều khiển tự vẽ bằng GDI nên có khác biệt về hiển thị, trình đọc màn hình và tỷ lệ DPI. Menu và hộp thoại hệ thống theo Windows.

## Gõ để chọn nhanh / Type to select

Khi danh sách đang có tiêu điểm, nhấn P để chọn và cuộn tới mục bắt đầu bằng P. Nhấn tiếp P để chuyển qua các mục cùng chữ cái. Gõ nhanh nhiều chữ, ví dụ Par để chọn Partner. Sau một giây ngừng gõ, ký tự tiếp theo bắt đầu lượt tìm mới. Nhấn Enter để mở. Tính năng này không thay đổi bộ lọc hoặc nội dung ô nhập.

With the file list focused, type the beginning of a name to select it. Repeating an initial cycles through matching names in the current sort order, including folders and files. Press Enter to open the selection.

## Quick Access / Truy cập nhanh

Use + in the upper left to pin the current folder. A check mark replaces + when the folder is pinned. Click the check mark to unpin it. Right-click a folder and choose Pin to TurboFiles Quick Access to pin it without navigating. TurboFiles stores these shortcuts separately from Windows Explorer.

Nhấn + cạnh Truy cập nhanh để ghim thư mục hiện tại. Thư mục mới ghim nằm trên cùng. Nhấp chuột giữa để mở trong thẻ mới. Nhấp chuột phải hoặc rê chuột rồi nhấn × để bỏ ghim. Thao tác bỏ ghim chỉ thay đổi danh sách phím tắt. Cuộn chuột ở thanh bên để xem các mục ngoài màn hình. Danh sách lưu tại %LOCALAPPDATA%\TurboFiles\quick-access.txt.

## Menu chuột phải

Nhấp phải trong danh sách để mở thẳng menu Shell cổ điển, kèm các lệnh TurboFiles. Nếu mục đã được chọn, tất cả mục đang chọn được gửi cùng lúc. Nhấp phải mục khác chỉ chọn mục đó. Nhấp phải vùng trống dưới danh sách để mở menu của thư mục hiện tại. Shift + nhấp phải yêu cầu thêm các lệnh mở rộng và ẩn lệnh riêng của ứng dụng.

Menu do Windows và các extension x64 tương thích cung cấp. Từng extension quyết định các lệnh phù hợp với loại tệp, số mục và trạng thái kho Git. Các extension chỉ cung cấp menu hiện đại hoặc cần dịch vụ riêng của Explorer có thể không hoạt động. Màu và ngôn ngữ của menu do hệ thống và extension quyết định. Dùng F5 nếu một lệnh bên ngoài thay đổi tệp sau khi menu đóng.

The application starts a separate instance of the same executable in STA mode for each menu. src/shell.rs binds the selected child IDs to the parent Shell folder, or requests the background view menu. The helper invokes native verbs. The main process handles tab navigation and inline renaming. The helper isolates crashes but has the same user permissions. Only use trusted extensions.

Run cargo test --release --locked -- --include-ignored to include tests that load installed extensions and open and cancel native menus. These checks do not execute third-party commands.

## Hộp thoại trong ứng dụng

Khi dùng Delete, nút xóa trên thanh công cụ hoặc lệnh Delete thông thường của Shell, hãy kiểm tra tên và thư mục trước khi xác nhận. Với danh sách dài, cuộn chuột hoặc dùng phím mũi tên lên/xuống để xem thêm. Esc và nút × hủy thao tác. Hủy được chọn mặc định. Dùng Tab để đổi nút và Enter để chọn. Hộp thoại lỗi và xác nhận mở nhiều thẻ cũng dùng giao diện sáng/tối của ứng dụng.

Cảnh báo riêng của Windows và các extension có thể xuất hiện tiếp. Thao tác Shift + Delete trong menu Shell và lệnh xóa riêng của extension tuân theo hành vi của Windows hay extension. Không phải mọi vị trí đều hỗ trợ Thùng rác.

## Build

Windows x64, stable Rust MSVC, Visual Studio C++ Build Tools, Windows 10/11 SDK. Run from this directory so Cargo reads .cargo/config.toml. The build script embeds the icon with the Windows SDK resource compiler.

```powershell
cargo test --locked
cargo clippy --all-targets --locked
cargo build --release --locked
```

The release executable is target/release/TurboFiles.exe. src/main.rs handles Win32 messages, tabs and background work. src/model.rs handles file operations. src/selection.rs handles group selection and batch transfers. src/ui.rs renders the visible rows.

## Performance

Run the executable with --bench from a scratch folder. It writes or replaces rust.csv, light.bmp and dark.bmp in that folder. The benchmark reads System32 eleven times, sorts and filters entries, and draws the visible rows into a 1160 × 660 buffer with a hidden window. The first run warms caches. Timing excludes window startup, background message delivery and display latency.
