//! Đồng bộ banner Discord. Thử lần lượt nhiều nguồn (proxy riêng → dstn profile → dstn banners → discordlookup),
//! không tải lại ảnh trùng, gỡ banner nếu proxy xác nhận "không có", và tự làm mới theo `banner_refresh`.
use crate::{dom::*, presence::enc};
use config::CONFIG;
use std::{cell::{Cell, RefCell}};
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::HtmlImageElement;

thread_local! {
    static SHOWN: RefCell<String> = RefCell::new(String::new());
    static LAST: Cell<f64> = Cell::new(0.0);
}

fn warn(msg: &str) { web_sys::console::warn_1(&JsValue::from_str(&format!("[banner] {}", msg))); }

fn svg_show(show: bool) {
    if let Some(s) = by_id("bannerSvg") {
        let st = s.get_attribute("style").unwrap_or_default().replace(";display:none", "");
        let _ = s.set_attribute("style", &if show { st } else { format!("{};display:none", st) });
    }
}

fn clear() {
    if let Some(img) = by_id("bannerImg") { set_hidden(&img, true); let _ = img.remove_attribute("src"); }
    svg_show(true);
    SHOWN.with(|s| s.borrow_mut().clear());
}

/// fetch JSON, `cache: no-store`, lỗi nếu HTTP không ok.
async fn json(url: &str) -> Result<JsValue, String> {
    let init = obj(&[("cache", JsValue::from_str("no-store"))]);
    let p = win().fetch_with_str_and_init(url, init.unchecked_ref());
    let r = JsFuture::from(p).await.map_err(|_| format!("không gọi được {}", url))?;
    let r: web_sys::Response = r.dyn_into().map_err(|_| "response".to_string())?;
    if !r.ok() { return Err(format!("{} {}", r.status(), url)); }
    JsFuture::from(r.json().map_err(|_| "json".to_string())?).await.map_err(|_| format!("JSON lỗi {}", url))
}

/// Tải ảnh trong nền; chỉ khi tải được mới đổi `src` (không nhấp nháy, không đổi nếu trùng).
async fn show(url: String) -> Result<(), String> {
    let img = by_id("bannerImg").ok_or("không có #bannerImg")?;
    if SHOWN.with(|s| *s.borrow() == url) && !img.has_attribute("hidden") { return Ok(()); }
    let t = HtmlImageElement::new().map_err(|_| "Image".to_string())?;
    let t2 = t.clone();
    let p = js_sys::Promise::new(&mut |res: js_sys::Function, rej: js_sys::Function| {
        let ok = Closure::once_into_js(move || { let _ = res.call0(&JsValue::NULL); });
        let er = Closure::once_into_js(move || { let _ = rej.call0(&JsValue::NULL); });
        t2.set_onload(Some(ok.unchecked_ref()));
        t2.set_onerror(Some(er.unchecked_ref()));
    });
    t.set_src(&url);
    JsFuture::from(p).await.map_err(|_| format!("không tải được ảnh {}", url))?;
    let _ = img.set_attribute("src", &url);
    set_hidden(&img, false);
    svg_show(false);
    SHOWN.with(|s| *s.borrow_mut() = url);
    Ok(())
}

fn cdn(id: &str, h: &str) -> String {
    format!("https://cdn.discordapp.com/banners/{}/{}{}?size=600", id, h, if h.starts_with("a_") { ".gif" } else { ".png" })
}

async fn load(id: String) {
    LAST.with(|l| l.set(js_sys::Date::now()));
    let q = enc(&id);
    // 1) proxy riêng (Cloudflare Worker): có {"url"} → hiện; không có → Discord xác nhận không có banner → gỡ
    let proxy = CONFIG.banner_proxy;
    if !proxy.is_empty() {
        let u = format!("{}{}id={}", proxy, if proxy.contains('?') { "&" } else { "?" }, q);
        match json(&u).await {
            Ok(j) => {
                let url = gs(&j, "url");
                if url.is_empty() { clear(); return; }
                match show(url).await { Ok(_) => return, Err(e) => warn(&e) }
            }
            Err(e) => warn(&format!("nguồn proxy lỗi: {}", e)),
        }
    }
    // 2) dstn profile → hash banner → CDN Discord
    match json(&format!("https://dcdn.dstn.to/profile/{}", q)).await {
        Ok(j) => {
            let mut h = gs(&g(&j, "user"), "banner");
            if h.is_empty() { h = gs(&g(&j, "user_profile"), "banner"); }
            if h.is_empty() { warn("profile không có banner"); }
            else { match show(cdn(&id, &h)).await { Ok(_) => return, Err(e) => warn(&e) } }
        }
        Err(e) => warn(&format!("nguồn dstn profile lỗi: {}", e)),
    }
    // 3) dstn banners (chống cache theo phút)
    match show(format!("https://dcdn.dstn.to/banners/{}?t={}", q, (js_sys::Date::now() / 60000.0).floor() as u64)).await {
        Ok(_) => return, Err(e) => warn(&e),
    }
    // 4) discordlookup
    match json(&format!("https://discordlookup.mesalytic.moe/v1/user/{}", q)).await {
        Ok(j) => {
            let b = gs(&g(&j, "banner"), "link");
            if b.is_empty() { warn("lookup không có banner"); }
            else { match show(b).await { Ok(_) => return, Err(e) => warn(&e) } }
        }
        Err(e) => warn(&format!("nguồn lookup lỗi: {}", e)),
    }
    warn("mọi nguồn đều thất bại (có thể chưa đặt banner, hoặc dịch vụ đang lỗi)");
}

pub fn init() {
    if !CONFIG.banner.is_empty() || !CONFIG.banner_sync || CONFIG.discord_id.is_empty() { return; }
    let id = CONFIG.discord_id.to_string();
    spawn_local(load(id.clone()));
    if CONFIG.banner_refresh > 0 {
        let id2 = id.clone();
        interval((CONFIG.banner_refresh as i32).saturating_mul(1000), move || { if !doc().hidden() { spawn_local(load(id2.clone())); } });
        on(doc().as_ref(), "visibilitychange", move |_: web_sys::Event| {
            if !doc().hidden() && js_sys::Date::now() - LAST.with(|l| l.get()) > 60000.0 { spawn_local(load(id.clone())); }
        }, false);
    }
}
