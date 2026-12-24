<div align="center">

# 🦀 DB-RUST

**Trình quản lý môi trường phát triển Local (PHP · MySQL · PostgreSQL · MongoDB · Redis) siêu nhẹ, hiệu năng cao, 100% Portable viết bằng Rust & Tauri v2.**

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri)](https://v2.tauri.app/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?logo=windows)](https://github.com/nhut-share-code/db-rust)
[![Portable](https://img.shields.io/badge/Mode-100%25%20Portable-22c55e)](#-kiến-trúc-thư-mục-portable)

<h3>
  <a href="https://github.com/nhut-share-code/db-rust/raw/main/db-rust.exe">
    ⬇️ Tải xuống DB-RUST (db-rust.exe — Windows x64 Portable)
  </a>
</h3>

<sub>Hoặc tải bản build tự động mới nhất tại mục <a href="https://github.com/nhut-share-code/db-rust/actions">GitHub Actions → Artifacts</a></sub>

</div>

---

## ✨ Tính năng nổi bật

- **🚀 Quản lý vòng đời dịch vụ:** Hỗ trợ **Start / Stop / Restart** từng dịch vụ và **Start All / Stop All**. Tiến trình chạy ẩn hoàn toàn trên Windows (`CREATE_NO_WINDOW`) và tự động dọn dẹp (`graceful shutdown`) khi thoát app để tránh tiến trình chạy ngầm.
- **📦 Tải tự động (Auto-Download) & Portable:** Tự động dò phiên bản mới nhất, tải và giải nén các dịch vụ vào thư mục `bin/<service>/<version>/`. Hỗ trợ cài trực tiếp từ file `.zip` có sẵn trên máy.
- **🛠️ Tích hợp sẵn giao diện Admin (1-Click):**
  - **MySQL:** Tự tải & mở **phpMyAdmin** (đăng nhập sẵn `root`).
  - **PostgreSQL:** Tự tải & mở **pgAdmin 4** (hoặc **Adminer** web siêu nhẹ).
  - **MongoDB:** Tự tải & mở **MongoDB Compass** kết nối sẵn `mongodb://127.0.0.1:27017`.
  - **Redis:** Tích hợp sẵn **Redis Console** ngay trong ứng dụng (`PING`, `KEYS *`, `DBSIZE`, `INFO`, `GET/SET`...).
- **📊 Giám sát & Chống xung đột Port:** Theo dõi trạng thái (`Running` / `Stopped` / `Error`), **PID**, **CPU %**, **RAM (MB)** theo thời gian thực. Tự động kiểm tra trùng Port trước khi khởi chạy và gợi ý Port trống.
- **📜 Log Viewer Realtime & Config nhanh:** Xem `stdout` / `stderr` trực tiếp theo từng dịch vụ và mở nhanh file cấu hình (`php.ini`, `my.ini`, `postgresql.conf`, `mongod.conf`, `redis.conf`).
- **💻 Quick Shell & System Tray:** Mở nhanh PowerShell đã nạp sẵn biến môi trường `PATH` của các dịch vụ đang dùng; thu gọn xuống khay hệ thống.

---

## 🗄️ Danh sách dịch vụ hỗ trợ

| Dịch vụ | Loại | Port mặc định | Giao diện quản trị (`Admin`) | Ghi chú kết nối mặc định |
| :--- | :--- | :---: | :--- | :--- |
| **PHP (FastCGI)** | Web Runtime | `8080` | — | Tự bật `mysqli`, `mbstring`, `openssl`, `pdo_mysql`, `pgsql` |
| **MySQL** | Relational DB | `3306` | **phpMyAdmin** / Adminer | Host: `127.0.0.1`, User: `root`, Pass: *(trống)* |
| **PostgreSQL** | Relational DB | `5432` | **pgAdmin 4** / Adminer | Host: `127.0.0.1`, User: `postgres`, Pass: *(trống)* |
| **MongoDB** | NoSQL Document | `27017` | **MongoDB Compass** | `mongodb://127.0.0.1:27017` |
| **Redis** | NoSQL Key-Value | `6379` | **Redis Console** (tích hợp) | `127.0.0.1:6379` |

---

## 📖 Hướng dẫn sử dụng nhanh

### Bước 1: Chuẩn bị thư mục Portable
1. Tải file [`db-rust.exe`](https://github.com/nhut-share-code/db-rust/raw/main/db-rust.exe).
2. Tạo một thư mục riêng (ví dụ `D:\DB-RUST\`) và đặt `db-rust.exe` vào đó rồi mở chạy.
   > 💡 **Lưu ý:** App không ghi vào Registry hay `Program Files`. Khi không dùng nữa, bạn chỉ cần bấm **Stop All** rồi xóa thư mục này là sạch hoàn toàn.

### Bước 2: Tải dịch vụ
1. Trên giao diện chính, bấm nút **`Tải tự động`** ở dòng dịch vụ bạn muốn dùng (ví dụ: **PHP**, **MySQL**, **PostgreSQL**, **MongoDB**, **Redis**).
2. Chờ thanh tiến trình tải và giải nén hoàn tất vào thư mục `bin/`.
   > 💡 Nếu mạng/DNS máy bạn chặn tải trực tiếp (đôi khi gặp với MySQL), bạn có thể copy link hiển thị để tải file `.zip` bằng trình duyệt, sau đó dán đường dẫn file `.zip` vừa tải vào ô **"file .zip đã tải sẵn trên máy"** và bấm **Bắt đầu tải**.

### Bước 3: Khởi chạy & Quản trị
1. Bấm **`Start`** ở dịch vụ cần dùng (hoặc **`Start All`**).
2. Khi trạng thái chuyển sang **`Running`**, bấm **`Admin`** ở dòng tương ứng để mở **phpMyAdmin**, **pgAdmin 4**, **MongoDB Compass** hoặc **Redis Console**.
3. Để đổi Port hoặc Phiên bản, hãy **Stop** dịch vụ đó, sửa trực tiếp trên bảng rồi bấm **Start** lại.

---

## 📁 Kiến trúc thư mục Portable

```text
DB-RUST/
├── db-rust.exe                 # File thực thi chính của ứng dụng
├── bin/                        # Chứa các gói dịch vụ & công cụ portable
│   ├── php/<version>/          # php-cgi.exe, php.exe, php.ini
│   ├── mysql/<version>/        # bin/mysqld.exe, my.ini
│   ├── postgresql/<version>/   # bin/postgres.exe, bin/initdb.exe
│   ├── mongodb/<version>/      # bin/mongod.exe, mongod.conf
│   ├── redis/<version>/        # redis-server.exe, redis.conf
│   └── tools/                  # phpMyAdmin, Adminer, pgAdmin 4, Compass
├── config/
│   └── app.toml                # Cấu hình version, port, auto_start
└── data/                       # Dữ liệu database (tách biệt hoàn toàn với bin/)
    ├── mysql/
    ├── postgresql/
    └── mongodb/
```

---

## 🛠️ Build từ mã nguồn

Dự án hỗ trợ tự động build qua [GitHub Actions](.github/workflows/build.yml) hoặc build trực tiếp trên máy có **Rust** + **Visual Studio C++ Build Tools**:

```powershell
cd src-tauri
cargo build --release
```
