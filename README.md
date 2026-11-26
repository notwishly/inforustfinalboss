# wishly — Rust + WebAssembly, host trên GitHub Pages

Viết lại trang `index.html` bằng Rust. **Là một trang web, không phải app**: HTML đầy đủ nội dung được sinh sẵn lúc build
(hiện ngay, đọc được cả khi tắt JS/WASM, tốt cho SEO); WASM chỉ lo phần động (Discord, nhạc, tuyết đọng, ánh sáng, kính lỏng).

```
crates/config   cấu hình duy nhất (sửa file này) — dùng chung cho gen + web
crates/gen      trình sinh trang tĩnh (std-only): template.html + style.css → dist/index.html
crates/web      WASM: perf, glow, snow, lens, presence (Lanyard), player, ui
public/         ảnh nền (img/bg.jpg) … được copy nguyên vào dist/
tools/          bench.cjs (giả lập máy yếu), trace.cjs (điểm nóng), preview.py, make_css.py, check.py
```

## Dùng
1. Sửa `crates/config/src/lib.rs`; bỏ ảnh nền vào `public/img/bg.jpg` (khuyên: WebP/JPEG ≤ 200 KB, 1600 px).
2. Đẩy lên nhánh `main`, vào **Settings → Pages → Source: GitHub Actions**. Workflow `.github/workflows/pages.yml` tự build + deploy.
3. Cục bộ: `./build.sh serve` → http://localhost:8080 (cần Rust 1.84, `wasm-bindgen-cli 0.2.100`, tuỳ chọn `wasm-opt`).

## Tối ưu cho máy yếu (đã đo trên bản gốc, xem bên dưới)
| Vấn đề trong bản gốc | Cách xử lý (hiệu ứng giữ nguyên) |
|---|---|
| `box-shadow` trong animation của chấm trạng thái → mỗi khung hình re-raster cả thẻ kính (**~90% main-thread khi idle**) | vòng sóng bằng pseudo-element `transform/opacity` (compositor, 0 paint). Tương tự nút phát |
| 1–2 canvas tuyết cỡ cả trang bị commit liên tục + đo `getBoundingClientRect` mỗi 3 khung | canvas nhỏ riêng từng phần tử (cuộn theo phần tử), IntersectionObserver/ResizeObserver thay cho đo rect, **vòng rAF tự dừng khi tuyết đầy** |
| `filter: blur` trên bông tuyết đang animate | làm mờ "nướng" vào sprite SVG (raster 1 lần) |
| Gradient tên chạy (`background-position`) repaint cả thẻ | tách layer riêng (`will-change`), tắt ở bậc Lite |
| Nội dung dựng bằng JS (`innerHTML`) sau khi tải | HTML sinh sẵn lúc build; nút "Come inside" chạy bằng CSS (không cần chờ WASM) |
| Filter blur SVG r=170 ở cảnh intro | `radialGradient` (cùng hình dạng, không filter) |
| Nền trôi dưới `backdrop-filter` (blur lại mỗi khung) | đóng băng ở bậc Lite/Ultra |
| Glow con trỏ: đọc/ghi layout xen kẽ theo từng sự kiện | gộp 1 vòng rAF (đọc rect trước, ghi sau), tự dừng khi đứng yên |
| Lens "liquid glass" tính bằng JS | tính bằng Rust/WASM, từng phần tử lúc rảnh, chỉ Chrome + bậc Full |

Bậc hiệu năng: `full → lite → ultra`. Khởi tạo bằng script 1 dòng trong `<head>` (≤4 core / ≤4 GB / saveData → `lite`),
rồi bộ điều tiết đo FPS thật sau khi vào trang (>40 ms/khung → lite; >55 ms → ultra). Ép thủ công: `?lite=0|1|2`.

## Giả lập máy yếu
```
cd tools && npm i && npx playwright install chromium && cd ..
node tools/bench.cjs --dir dist --label rust --cpu 4 --cores 2 --mem 2      # CPU ×4 chậm hơn, 2 core, 2 GB
node tools/trace.cjs dist '' 4                                              # tổng thời gian main-thread theo loại
```
`bench.cjs` mock Lanyard, chặn mạng ngoài, phục vụ gzip như GitHub Pages, đo 4 pha (enter/idle/scroll/hover): fps, p95/p99, khung >33 ms,
% main-thread, ms script/layout/style. Thêm `--budget` để CI thất bại khi vượt ngưỡng. Lưu ý: `% busy` bị thổi phồng một chút vì chính bộ lấy mẫu rAF ép khung hình;
dùng `trace.cjs` cho chi phí thật.

### Số đo (Chromium headless, kết xuất phần mềm, 412×860 @2x, 2 core, 2 GB, CPU ×4)
| | Bản gốc | Bản mới (HTML+CSS tĩnh, chưa gồm WASM)* |
|---|---|---|
| FCP | 640–890 ms | **360 ms** |
| Total blocking time | 410–460 ms | **0 ms** |
| idle: fps | 7.7–8.4 | **44.8** |
| main-thread 4 s idle (trace, tắt rAF) | 3760 ms | **138 ms** |
| hover: fps (CPU ×6) | 10.5 | **37.1** |
| Truyền tải (gzip) | 186 KB | 167 KB (+ WASM, chưa đo) |

\* Phần WASM **chưa được biên dịch/đo** — xem mục dưới. Cuộn trang đo rất nhiễu trên máy 1 core (cùng cấu hình chạy 2 lần cho 25 và 47 fps); thử bỏ `saturate/brightness` hay tắt hẳn `backdrop-filter` cũng không cải thiện ổn định, nên giữ nguyên thiết kế hiện tại. Bậc `ultra` vẫn tắt `backdrop-filter` cho máy rất yếu.

## Banner Discord (`banner.rs`)
Cấu hình trong `crates/config`: `banner_sync`, `banner_proxy`, `banner_refresh`. Thứ tự nguồn: proxy riêng → `dcdn.dstn.to/profile` (hash → CDN Discord)
→ `dcdn.dstn.to/banners` (chống cache theo phút) → `discordlookup`. Chỉ đổi ảnh khi tải thành công; trùng URL thì bỏ qua; mỗi nguồn lỗi in `console.warn("[banner] …")`.
Proxy (Cloudflare Worker) được gọi `GET <proxy>?id=<discord_id>` và phải trả JSON `{"url": "..."}`; JSON không có `url` = Discord xác nhận không có banner → gỡ ảnh, hiện lại banner SVG.
`banner_refresh > 0` (giây) → tự kiểm tra lại khi tab đang hiện, và khi quay lại tab sau > 60 s.

## ⚠ Trạng thái kiểm chứng (đọc kỹ)
Môi trường tạo ra dự án này **không có Rust toolchain và không có mạng**, nên:
- **Chưa `cargo build` lần nào.** Mã Rust đã được rà soát thủ công + `tools/check.py` (cân bằng ngoặc, đối chiếu feature `web-sys`, tên module/hàm) nhưng
  rất có thể còn vài lỗi biên dịch. Hãy chạy `./build.sh` hoặc push lên GitHub; dán lỗi (nếu có) để sửa tiếp.
- HTML/CSS tĩnh (phần chiếm phần lớn chi phí) **đã được đo thật** qua `tools/preview.py` — bản mô phỏng của `gen` — và so ảnh chụp với bản gốc.
- Phần WASM (tuyết đọng, presence, player, glow, lens) **chưa chạy thử trong trình duyệt**; player (YouTube/SoundCloud/Spotify) là phần phức tạp nhất.
- Phiên bản ghim: Rust 1.84.0, wasm-bindgen / wasm-bindgen-cli 0.2.100, web-sys 0.3.77. Lần build đầu sẽ sinh `Cargo.lock` — hãy commit nó.
- Khác biệt so với bản JS: snow dùng canvas theo từng phần tử (hình ảnh giống, cách vẽ khác); không còn `capture` listener `play` toàn cục
  (âm lượng áp dụng khi đổi giá trị / khi engine sẵn sàng); `.hobby`/`.nameside` bỏ `overflow:hidden` để tuyết hiển thị phía trên mép.
