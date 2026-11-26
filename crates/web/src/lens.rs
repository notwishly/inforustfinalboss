//! "Liquid glass": bản đồ dịch chuyển (feImage) sinh bằng Rust, cho backdrop-filter của Chrome.
//! Chỉ chạy bậc Full, trình duyệt Chrome (không iOS), mỗi lần một phần tử lúc rảnh rỗi.
use crate::{dom::*, perf};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{prelude::*, Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, ImageData};

const SEL: &str = ".card,.player,.btn,#mglass,.vbox";
thread_local! { static ID: Cell<u32> = Cell::new(0); }

fn supported() -> bool {
    let ua = win().navigator().user_agent().unwrap_or_default();
    global_has(&["chrome"]) && !ua.contains("iPhone") && !ua.contains("iPad")
        && !win().match_media("(prefers-reduced-transparency: reduce)").ok().flatten().map(|m| m.matches()).unwrap_or(false)
}

struct Cf { s: f64, bx: f64, by: f64, kx: f64, ky: f64 }
fn cfg(el: &Element) -> Cf {
    let m = |s: &str| el.matches(s).unwrap_or(false);
    if m(".player") { Cf { s: 36.0, bx: 18.0, by: 11.0, kx: 1.0, ky: 0.8 } }
    else if m("#mglass") { Cf { s: 64.0, bx: 24.0, by: 18.0, kx: 1.25, ky: 1.0 } }
    else if m(".vbox") { Cf { s: 46.0, bx: 18.0, by: 13.0, kx: 1.25, ky: 1.0 } }
    else if m(".btn") { Cf { s: 54.0, bx: 22.0, by: 16.0, kx: 1.2, ky: 1.0 } }
    else { Cf { s: 92.0, bx: 44.0, by: 28.0, kx: 1.3, ky: 0.95 } }
}

fn lens_for(el: &Element) {
    let h: HtmlElement = match el.clone().dyn_into() { Ok(h) => h, Err(_) => return };
    let (w, hh) = (h.offset_width() as f64, h.offset_height() as f64);
    if w < 40.0 || hh < 30.0 { return; }
    let key = format!("{}x{}", w, hh);
    if el.get_attribute("data-lk").as_deref() == Some(key.as_str()) { return; }
    let _ = el.set_attribute("data-lk", &key);
    let cs = win().get_computed_style(el).ok().flatten();
    let r = cs.and_then(|c| c.get_property_value("border-top-left-radius").ok()).map(|s| parse_px(&s)).unwrap_or(0.0).min(w / 2.0).min(hh / 2.0);
    let cf = cfg(el);
    let (bx, by) = (cf.bx.min(w * 0.4), cf.by.min(hh * 0.45));
    let q = if w * hh > 60000.0 { 0.5 } else { 1.0 };
    let (mw, mh) = ((w * q).round().max(2.0) as usize, (hh * q).round().max(2.0) as usize);
    let (kx, ky, hw, hh2) = (w / mw as f64, hh / mh as f64, w / 2.0, hh / 2.0);
    let mut d = vec![0u8; mw * mh * 4];
    let mut i = 0;
    for y in 0..mh {
        for x in 0..mw {
            let (sx, sy) = ((x as f64 + 0.5) * kx - hw, (y as f64 + 0.5) * ky - hh2);
            let (px, py) = (sx.abs() - (hw - r), sy.abs() - (hh2 - r));
            let (ox, oy) = (px.max(0.0), py.max(0.0));
            let o = (ox * ox + oy * oy).sqrt();
            let mut t = -(o + px.max(py).min(0.0) - r);
            let (sgx, sgy) = (if sx < 0.0 { -1.0 } else { 1.0 }, if sy < 0.0 { -1.0 } else { 1.0 });
            let (mut nx, mut ny) = if o > 0.0 { (ox / o * sgx, oy / o * sgy) } else if px > py { (sgx, 0.0) } else { (0.0, sgy) };
            t /= nx.abs() * bx + ny.abs() * by;
            let m = if t >= 0.0 && t < 1.0 { 1.0 - (t * (2.0 - t)).sqrt() } else { 0.0 };
            nx *= cf.kx; ny *= cf.ky;
            d[i] = (128.0 - (127.0 * nx * m).max(-127.0).min(127.0)) as u8;
            d[i + 1] = (128.0 - 127.0 * ny * m) as u8;
            d[i + 2] = 128;
            d[i + 3] = 255;
            i += 4;
        }
    }
    let canvas: HtmlCanvasElement = match doc().create_element("canvas").ok().and_then(|c| c.dyn_into().ok()) { Some(c) => c, None => return };
    canvas.set_width(mw as u32);
    canvas.set_height(mh as u32);
    let ctx: CanvasRenderingContext2d = match canvas.get_context("2d").ok().flatten().and_then(|c| c.dyn_into().ok()) { Some(c) => c, None => return };
    let img = match ImageData::new_with_u8_clamped_array_and_sh(Clamped(&d[..]), mw as u32, mh as u32) { Ok(i) => i, Err(_) => return };
    let _ = ctx.put_image_data(&img, 0.0, 0.0);
    let url = match canvas.to_data_url() { Ok(u) => u, Err(_) => return };
    let id = ID.with(|c| { c.set(c.get() + 1); c.get() });
    let fid = format!("lg{}", id);
    if let Some(defs) = by_id("lensdefs") {
        let html = format!(
            r#"<filter id="{fid}" x="0" y="0" width="{w}" height="{hh}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="{url}" x="0" y="0" width="{w}" height="{hh}" preserveAspectRatio="none" result="m"/><feDisplacementMap in="SourceGraphic" in2="m" scale="{:.1}" xChannelSelector="R" yChannelSelector="G"/></filter>"#, cf.s);
        let _ = defs.insert_adjacent_html("beforeend", &html);
    }
    let v = format!("url(#{fid}) blur(1px) saturate(1.8) brightness(1.1)");
    style(el, "-webkit-backdrop-filter", &v);
    style(el, "backdrop-filter", &v);
    if let Some(old) = el.get_attribute("data-lf").and_then(|o| by_id(&o)) { old.remove(); }
    let _ = el.set_attribute("data-lf", &fid);
}

pub fn init() {
    if perf::lite() || !supported() { return; }
    let targets = qa(SEL);
    // một phần tử mỗi lần rảnh để không chặn main-thread
    let queue = Rc::new(std::cell::RefCell::new(targets.clone()));
    let q2 = queue.clone();
    raf_loop(move |_| {
        if perf::lite() { return false; }
        if has(&root(), "rs") { return true; }
        let next = q2.borrow_mut().pop();
        match next { Some(e) => { lens_for(&e); true } None => false }
    });
    // đổi kích thước → tính lại (gộp 160 ms)
    let t = Rc::new(Cell::new(0));
    let cb = Closure::wrap(Box::new(move |_: js_sys::Array, _: web_sys::ResizeObserver| {
        if perf::lite() { return; }
        clear_timeout(t.get());
        t.set(timeout(160, || { for e in qa(SEL) { lens_for(&e); } }));
    }) as Box<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>);
    if let Ok(ro) = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) { for e in &targets { ro.observe(e); } }
    cb.forget();
}
