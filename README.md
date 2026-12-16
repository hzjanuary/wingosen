<div align="center">

<img src="settings/ngosen-256.png" alt="Logo Ngó Sen" width="128">

# Ngó Sen cho Windows

**Bộ gõ tiếng Việt cho Windows, dạng dịch vụ văn bản Text Services Framework (TSF).**

[![Release](https://img.shields.io/github/v/release/ngosen/wingosen?label=version&color=1f6e5c)](https://github.com/ngosen/wingosen/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0-1f6e5c)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows-10%20%C2%B7%2011%20(64--bit)-c9a96e)](#cai-dat)

[Tính năng](#tinh-nang) · [Cài đặt](#cai-dat) · [Cửa sổ cài đặt](#cua-so-cai-dat) · [Ứng dụng đã thử](#ung-dung-da-thu) · [Gỡ cài đặt](#go-cai-dat) · [English](#english)

</div>

---

Ngó Sen cho Windows là bộ gõ tiếng Việt dùng chung lõi gõ với [Ngó Sen trên Linux](https://github.com/ngosen/ngosen), hỗ trợ Telex, VNI, VIQR và bàn phím Microsoft. Ở những nơi app cho phép (như Notepad), chữ hiện và sửa thẳng tại chỗ không gạch chân; với Word, trình duyệt, Zalo, WPS Office (cả app 32-bit), VS Code hay Windows Terminal, bộ gõ tự chọn cách sửa chữ phù hợp cho từng nơi.

Đây là bộ gõ hiện đại, gõ qua TSF (Text Services Framework, hệ thống bộ gõ chính thức có sẵn của Windows) giống cách các bộ gõ của chính Windows hoạt động, không móc bàn phím như UniKey hay EVKey. Phần bộ gõ là mã gốc viết bằng Rust, còn cửa sổ cài đặt là ứng dụng Windows gốc dùng WPF trên .NET Framework 4.8, đã có sẵn trên Windows 10 (bản 1903 trở lên) và Windows 11 nên không cần cài thêm gì.

Một vài điểm tiện khi gõ hằng ngày:

- Chuyển Anh/Việt bằng `Ctrl+Shift` (đổi được sang `Alt+Z` hoặc `Ctrl+Space`) hay bấm biểu tượng `V` / `E` dưới thanh tác vụ.
- Quên bật tiếng Việt mà gõ nhầm `tieengs vieetj`, chỉ cần bấm phím chuyển sang tiếng Việt là đổi lại thành `tiếng việt`.
- Giữ lại đúng từ tiếng Anh lỡ bị đổi dấu (`issue`), bỏ phím thừa (`dduowjcd` thành `được`) và tách từ bị dính (`coongty` thành `công ty`).
- Có sẵn gõ tắt, tự bung chữ viết tắt khi chat (`ko` thành `không`, `dc` thành `được`) và chuyển mã (`TCVN3`, `VNI Windows`… sang `Unicode`).

Cửa sổ cài đặt mở từ Start menu hoặc biểu tượng trên thanh tác vụ. Thay đổi được lưu ngay và áp dụng cho các app đang chạy, kèm ô gõ thử và trang **Kiểm tra máy**. Đây là các bản test cho Windows 10 và 11 (64-bit).

## Mục lục

- [✨ Tính năng nổi bật](#tinh-nang)
- [📦 Cài đặt](#cai-dat)
- [⚙️ Cửa sổ cài đặt](#cua-so-cai-dat)
- [🖥️ Ứng dụng đã thử](#ung-dung-da-thu)
- [🗑️ Gỡ cài đặt](#go-cai-dat)
- [🛠️ Dành cho nhà phát triển](#nha-phat-trien)
  - [Cách build](#cach-build)
  - [Cấu trúc repository](#cau-truc-repository)
- [📜 Giấy phép](#giay-phep)
- [English](#english)

<a id="tinh-nang"></a>

## ✨ Tính năng nổi bật

- **Kiểu gõ:** Telex, VNI, Telex + VNI, Telex + VNI + VIQR, VIQR và bàn phím Microsoft. Mặc định đặt dấu thanh theo kiểu mới (`hoà`, `thuý`); kiểu cũ chỉnh trong cài đặt.
- **Phím chuyển Anh/Việt:** nhấn rồi thả riêng `Ctrl+Shift` để chuyển giữa tiếng Việt và tiếng Anh, hoặc bấm biểu tượng dưới thanh tác vụ (`V` / `E`). Có thể đổi sang `Alt+Z` hoặc `Ctrl+Space` (trang **Phím**), hoặc không dùng phím nào; app đang mở phía trước sẽ không còn nhận phím đó. Trình cài đặt tắt phím tắt đổi bố cục `Ctrl+Shift` của Windows và trình gỡ cài đặt bật lại như cũ. Trạng thái được nhớ qua các lần đăng nhập.
- **Cứu chữ:** chữ lỡ gõ khi đang ở tiếng Anh (`tieengs vieetj`) được gõ lại có dấu (`tiếng việt`) khi bấm phím chuyển sang tiếng Việt; bấm `Esc` trong vòng 5 giây để trả lại chữ cũ. Chỉ chạy khi mọi từ đều nhận dấu và không có từ tiếng Anh thông dụng nào (`check this` giữ nguyên), chỉ giữ tới trước lúc bấm chuột, bấm phím tắt hoặc phím như mũi tên hay `Enter`, và chỉ ở nơi đọc lại được chữ (Notepad, trình duyệt): không chạy trong terminal, trình soạn code như VS Code, Notepad++, Zalo, app Java, không chạy trong ô mật khẩu, ô số hay thanh địa chỉ, không chạy với VIQR và không chạy sau khi chuyển từ thanh tác vụ. Tắt bằng giá trị DWORD `RetypeAfterSwitch` = 0. Các phím đã gõ chỉ giữ trong bộ nhớ.
- **Phím chốt chữ:** nhấp riêng phím `Ctrl` (hoặc `Shift`, hoặc tắt) để giữ nguyên từ đang gõ như đang hiện, để các phím gõ tiếp không ghép vào từ đó. Ở những nơi sửa chữ tại chỗ (Notepad, app WPF), nhấp liên tiếp phím này trên một từ chỉ gõ bằng chữ cái sẽ đổi qua lại giữa dạng phím đã gõ và dạng có dấu (`tiếng`, `tieengs`, `tiếng`); từ đang hiện dạng phím (`tunx`) được lên dấu ngay ở lần nhấp đầu tiên. Bấm phím khác sẽ kết thúc việc đổi qua lại.
- **Kết thúc từ và giữ từ tiếng Anh:** `Space` và dấu câu không tạo dấu sẽ kết thúc từ, và từ tiếng Anh lỡ bị đổi sang tiếng Việt được trả lại đúng phím đã gõ (`issue`, không thành `isue`). Trong terminal, `Enter` cũng trả lại từ như vậy (`less`, không thành `les`), không chạy gõ tắt hay chữ viết tắt. Ở nơi `Backspace` lấy lại được chữ (không phải trong terminal hay Zalo chẳng hạn), `Space` còn bỏ phím thừa (`dduowjcd` thành `được `) và tách từ bị dính (`coongty` thành `công ty `); bấm `Backspace` ngay sau phím `Space` đó sẽ trả lại từ đúng như trước khi bấm `Space` (`đượcd`, `côngty`).
- **Gõ tắt (macro):** viết tắt kèm `Space` hoặc dấu câu sẽ đổi thành cụm chữ của nó, mặc định giữ kiểu chữ hoa/thường lúc gõ từ tắt. `Enter` cũng bung gõ tắt ở nơi sửa chữ tại chỗ hoặc dùng composition (Notepad, trình duyệt, app Electron), không bung trong terminal, Notepad++ hay các app khác được sửa qua cửa sổ của chúng. Gõ tắt không tới được ô tìm kiếm Start và các app app-container khác, vì chúng có thể không đọc được bảng gõ tắt.
- **Chữ viết tắt khi chat:** các chữ quen thuộc như `ko` → `không` và `dc` → `được` tự bung (bật sẵn), chỉ ở nơi `Backspace` lấy lại được chữ (không phải trong terminal hay Zalo chẳng hạn). Chữ bung khi bấm `Space`, `Enter` hoặc dấu kết thúc câu; trong `ae@x` hay `ko_x` thì giữ nguyên như gõ, và `Shift+Space` không làm bung chữ. Bấm `Backspace` ngay sau phím `Space` vừa bung sẽ trả lại chữ viết tắt; sau `Enter` hay dấu câu thì chỉ xoá phím đó. Muốn giữ nguyên một chữ cố định như lúc gõ, chọn nó trong danh sách ở cửa sổ cài đặt (lưu tại `%LOCALAPPDATA%\NgoSen\kept-chat-shorthand`). Nếu có gõ tắt trùng chữ viết tắt thì gõ tắt được ưu tiên.
- **Trình soạn code xây từ VS Code (VS Code, Cursor, Windsurf, Antigravity và các trình soạn dùng chung tệp của nó):** terminal tích hợp bên trong được xử lý như console. Một ô nhập liệu ở đó được tính là terminal cho tới khi nó hiện ra một phím đã nhận (chữ số, dấu câu, `Backspace` xoá được chữ, hoặc chữ đứng sau con trỏ), nên câu lệnh không bao giờ bị bung chữ viết tắt khi chat, tự đoán chữ, bỏ phím thừa hay bung gõ tắt ở phím `Enter`; các ô nhập của chính trình soạn thảo có thể chưa áp dụng các tính năng này cho vài từ đầu tiên.

<a id="cai-dat"></a>

## 📦 Cài đặt

Tải `NgoSen-Setup-<version>.exe` từ trang [Releases](https://github.com/ngosen/wingosen/releases) và chạy từ chính tài khoản sẽ dùng để gõ, không cần quyền quản trị viên (`/S` để chạy không hiện cửa sổ; mã thoát lấy theo mã của script: `0` xong, `3010` đăng xuất hoặc khởi động lại trước, `2` từ chối trước khi thay đổi gì, `1` lỗi). Trình cài đặt chạy cùng bộ script với `install.cmd` trong thư mục `dist/ngosen-…`; tệp `install.cmd` đó vẫn chạy độc lập được. Việc cài đặt gồm hai phần:

- **Phần cho máy:** yêu cầu quyền quản trị viên. Cài vào `C:\Program Files\NgoSen` (DLL x86 vào `C:\Program Files (x86)\NgoSen`) và đăng ký các DLL dưới tên `ngosen-tsf-*.dll` (x64) và `ngosen-tsf32-*.dll` (x86).
- **Phần cho người dùng:** chạy dưới tài khoản của bạn. Thêm Ngó Sen vào danh sách bộ gõ tiếng Việt của bạn, kèm cài đặt của bạn, phím `Ctrl+Shift` và mục trong Start menu.

Người dùng thường nhập mật khẩu của một tài khoản khác tại hộp thoại hỏi quyền vẫn nhận Ngó Sen trong chính tài khoản của mình. Người dùng thứ hai trên cùng máy cũng chạy `install.cmd`: khi bản build này đã được cài sẵn rồi thì không cần hỏi quyền nữa. Mỗi bản build có tên DLL mới, vì một DLL đang nạp trong app đang chạy không thể bị ghi đè. Chuyển bộ gõ bằng `Win+Space`.

Những bàn phím khác bạn đã có sẵn dưới mục tiếng Việt (Telex, Number Key hoặc bố cục tiếng Việt sẵn có của Windows, hay bộ gõ khác) được bỏ khỏi danh sách khi cài để `Win+Space` không nhảy nhầm vào; nếu một trong số đó từng là bộ gõ mặc định, Ngó Sen trở thành mặc định. Các chương trình tự móc bàn phím như UniKey hay EVKey không tắt theo cách này được: trang **Kiểm tra máy** sẽ cảnh báo khi có một chương trình như vậy đang chạy.

Trên máy chưa có tiếng Việt trong danh sách ngôn ngữ, hãy khởi động lại Windows (hoặc đăng xuất rồi đăng nhập lại) một lần sau khi cài: trước lúc đó Windows giữ bố cục bàn phím tiếng Việt dưới Ngó Sen và hàng phím số gõ ra chữ cái tiếng Việt.

Ngay sau khi gỡ cài đặt, lần cài tiếp theo sẽ chờ khởi động lại máy: các tệp mà DLL cũ còn giữ mở sẽ được xoá lúc đó.

<a id="cua-so-cai-dat"></a>

## ⚙️ Cửa sổ cài đặt

Mở **"Ngó Sen"** trong Start menu, hoặc chọn **"Cài đặt…"** trong menu của biểu tượng trên thanh tác vụ. Thay đổi được lưu ngay và áp dụng cho các app đang chạy. Các trang:

- **Gõ chữ:** kiểu gõ, vị trí đặt dấu thanh, chỗ `w` gõ `ư` và `[ ]` gõ `ơ ư`, giữ nguyên từ bắt đầu bằng `/` như lúc gõ, hai phím `Space` gõ ". " và `--` gõ `—`, viết hoa sau `. ! ?` và ở đầu dòng (tất cả đều tắt sẵn, giống trên Linux), kèm ô gõ thử.
- **Gõ tắt:** bật/tắt gõ tắt, kiểu viết hoa, bật/tắt chữ viết tắt khi chat kèm danh sách cho phép giữ nguyên từng chữ như lúc gõ, và bảng gõ tắt có tìm kiếm, nhập và xuất tệp.
- **Chuyển mã:** đổi bảng mã cho đoạn chữ dán vào giữa các bảng mã tiếng Việt (`TCVN3`, `VNI Windows`, `VISCII`, …, mặc định sang `Unicode`), kèm đổi chữ hoa/thường và bỏ dấu, rồi sao chép kết quả. Một phím tắt (`Ctrl+Shift+F9` hoặc `Ctrl+Alt+F9`, tắt sẵn) đổi trực tiếp đoạn chữ đang chọn trong app: trong Word đổi từng chữ cái một để giữ nguyên định dạng từng chữ; ở nơi khác đổi qua clipboard rồi trả lại clipboard sau đó.
- **Phím:** phím chốt chữ và phím chuyển Anh/Việt.
- **Giao diện:** biểu tượng có màu hoặc chữ `V` / `E` đơn giản trên thanh tác vụ.
- **Kiểm tra máy:** kiểm tra những gì trình cài đặt đã thiết lập, cảnh báo khi còn bàn phím tiếng Việt khác trong danh sách ngôn ngữ hoặc có chương trình gõ tiếng Việt đang chạy (UniKey, EVKey, OpenKey, GoTiengViet), công tắc `Log` và báo cáo có thể sao chép.
- **Giới thiệu:** version, trang web, nơi báo lỗi, ghi công.

Cài đặt được lưu trong `HKCU\Software\NgoSen` (`settings/keys.tsv` liệt kê các giá trị mà cửa sổ chỉnh sửa); bảng gõ tắt nằm ở subkey `Macros`.

- `Log` (DWORD): `0` tắt (mặc định), `1` ghi sự kiện vào `%LOCALAPPDATA%\NgoSen\ime.log`, `2` thêm một dòng cho mỗi quyết định xử lý phím. Log chỉ lưu sự kiện và bộ đếm, không bao giờ lưu chữ đã gõ hay dòng gõ tắt.
- `Mode` (chuỗi, không có trong cửa sổ cài đặt): `auto` (mặc định), `inplace` hoặc `composition` chọn cách TSF sửa một từ. Terminal và các app được sửa chữ qua cửa sổ của chúng vẫn đi theo đường riêng.

<a id="ung-dung-da-thu"></a>

## 🖥️ Ứng dụng đã thử

Bộ gõ tự chọn cách sửa chữ cho từng app:

- **App lộ nội dung văn bản cho TSF (Notepad):** sửa trực tiếp tại chỗ, rồi đọc lại.
- **Word và PowerPoint:** dùng composition ngay từ chữ cái đầu tiên, để hoàn tác một từ chỉ trong một bước.
- **Cửa sổ Chromium (trình duyệt, app Electron, WebView2):** dùng composition.
- **App IMM32 có báo lại văn bản:** sửa qua cửa sổ của app, dùng lệnh trình soạn thảo trong Notepad++ và các trình soạn Scintilla khác, còn nơi khác dùng `Backspace` và ký tự.
- **App IMM32 không báo văn bản (app Java, LibreOffice, WPS Office):** dùng composition.
- **Console (Windows Terminal, conhost, Alacritty):** sửa từ bằng các ký tự `DEL`.
- **Zalo:** gửi `Backspace` và ký tự tới cửa sổ của app.

<a id="go-cai-dat"></a>

## 🗑️ Gỡ cài đặt

`Settings > Apps` có liệt kê Ngó Sen; gỡ tại đó (hoặc chạy `uninstall.cmd`) theo trình tự ngược lại lúc cài: phần của bạn trước, rồi tới phần của máy. Gỡ từ `Settings > Apps` vẫn giữ lại các từ mà Ngó Sen đã học cho lần cài sau; `uninstall.cmd` xoá luôn cả phần đó.

Khi gỡ, bộ gõ trả lại các bàn phím tiếng Việt đã bỏ khi cài, khôi phục bộ gõ mặc định trước đó và bật lại phím tắt đổi bố cục `Ctrl+Shift` của Windows. Ngay sau khi gỡ, lần cài tiếp theo sẽ chờ khởi động lại máy để xoá các tệp mà DLL cũ còn mở.

<a id="nha-phat-trien"></a>

## 🛠️ Dành cho nhà phát triển

<a id="cach-build"></a>

### Cách build

Cần Docker để build các DLL và cửa sổ cài đặt.

```sh
cargo test -p wingosen-typing   # trên Linux
tools/build/build.sh x64        # chỉ build DLL: x64, x86 hoặc all, vào dist/
tools/package.sh                # cả hai DLL, cửa sổ cài đặt và script trong dist/ngosen-<version>-<stamp>/,
                                # và tạo dist/NgoSen-Setup-<version>.exe từ thư mục đó
```

<a id="cau-truc-repository"></a>

### Cấu trúc repository

- `crates/wingosen-typing`: theo dõi từ, gõ tắt và quy tắc cài đặt độc lập nền tảng; test trên Linux.
- `crates/wingosen-tsf`: DLL TSF (chỉ cho Windows).
- `settings/`: cửa sổ cài đặt (WPF, .NET Framework 4.8).
- `installer/`: các script cài đặt/gỡ cài đặt cho bản test.
- `tools/build/`: các container biên dịch chéo DLL bằng llvm-mingw và build cửa sổ cài đặt bằng .NET SDK.
- `tools/vmtest/`, `crates/vmtest-probe`: bộ đo kiểm cho máy ảo Windows.

<a id="giay-phep"></a>

## 📜 Giấy phép

GPL-3.0-only. Lõi gõ chữ lấy từ `ngosen-bamboo` trong [ngosen/ngosen](https://github.com/ngosen/ngosen) (LGPL-2.1-or-later), xây dựng trên [bamboo-core](https://github.com/bamboo-vi/bamboo-core) (MIT).

<a id="english"></a>

## English

Ngó Sen for Windows is a Vietnamese input method built as a Text Services Framework (TSF) text service; wingosen is
only the repository name. It shares its typing core with [Ngó Sen for Linux](https://github.com/ngosen/ngosen)
and offers Telex, VNI and VIQR, Cứu chữ (retyping text typed in English by mistake), macros, chat abbreviations and a
charset converter. Download `NgoSen-Setup-<version>.exe` from [Releases](https://github.com/ngosen/wingosen/releases)
and run it without administrator rights; it needs 64-bit Windows 10 or 11. Licensed under GPL-3.0-only.
The rest of this page is in Vietnamese.
