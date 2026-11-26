//! wishly — phần động của trang (Rust → WebAssembly). Nội dung tĩnh do crate `gen` sinh sẵn trong index.html.
#![allow(deprecated)] // set_fill_style: bản web-sys ghim chưa có set_fill_style_str
mod banner;
mod dom;
mod glow;
mod lens;
mod perf;
mod player;
mod presence;
mod snow;
mod ui;

use dom::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    let h = root();
    add(&h, "wasm"); // bật các quy tắc CSS cần WASM (reveal khi cuộn…)
    perf::init();
    ui::init();
    glow::init();
    snow::init();
    presence::init();
    player::init();
    // việc nặng để sau khung hình đầu: không chặn lần vẽ đầu tiên / tương tác đầu tiên
    timeout(300, lens::init);

    match by_id("open") {
        Some(b) => on(b.as_ref(), "click", |_: web_sys::Event| ui::enter(), false),
        None => ui::enter(),
    }
    if has(&h, "in") { ui::enter(); } // người dùng đã bấm trước khi WASM tải xong
}
