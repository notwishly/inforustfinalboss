//! Phần còn lại: đồng hồ, đếm kỹ năng, hiện dần khi cuộn, tạm dừng animation ngoài màn hình, favicon xoay.
use crate::{dom::*, perf};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlImageElement};

struct Skill { n: Element, bar: Element, to: f64, w: String }
thread_local! {
    static SKILLS: std::cell::RefCell<Vec<Skill>> = std::cell::RefCell::new(Vec::new());
    static ENTERED: Cell<bool> = Cell::new(false);
}

fn io(cb: Closure<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>, opts: &JsValue) -> Option<web_sys::IntersectionObserver> {
    let o = web_sys::IntersectionObserver::new_with_options(cb.as_ref().unchecked_ref(), opts.unchecked_ref()).ok();
    cb.forget();
    o
}

fn clock() {
    let t = (js_sys::Date::now() / 1000.0) as i64 + 7 * 3600; // GMT+7 cố định, không cần Intl
    let s = t.rem_euclid(86400);
    text("clock", &format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60));
}

fn favicon_spin() {
    if !config::CONFIG.favicon_spin || perf::lite() { return; }
    if win().match_media("(pointer:coarse)").ok().flatten().map(|m| m.matches()).unwrap_or(false) { return; }
    let link = match q("link[rel=icon]") { Some(l) => l, None => return };
    let src = match link.get_attribute("href") { Some(s) if s.starts_with("data:") => s, _ => return };
    let cv: HtmlCanvasElement = match doc().create_element("canvas").ok().and_then(|c| c.dyn_into().ok()) { Some(c) => c, None => return };
    cv.set_width(64); cv.set_height(64);
    let cx: CanvasRenderingContext2d = match cv.get_context("2d").ok().flatten().and_then(|c| c.dyn_into().ok()) { Some(c) => c, None => return };
    let img = match HtmlImageElement::new() { Ok(i) => i, Err(_) => return };
    let (img2, angle) = (img.clone(), Rc::new(Cell::new(0.0f64)));
    on(img.as_ref(), "load", move |_: web_sys::Event| {
        let (img, cv, cx, link, angle) = (img2.clone(), cv.clone(), cx.clone(), link.clone(), angle.clone());
        interval(140, move || {
            if doc().hidden() || perf::lite() || has(&root(), "scrolling") { return; }
            angle.set(angle.get() + 0.12);
            cx.clear_rect(0.0, 0.0, 64.0, 64.0);
            cx.save();
            let _ = cx.translate(32.0, 32.0);
            let _ = cx.rotate(angle.get());
            let _ = cx.draw_image_with_html_image_element_and_dw_and_dh(&img, -30.0, -30.0, 60.0, 60.0);
            cx.restore();
            if let Ok(u) = cv.to_data_url() { let _ = link.set_attribute("href", &u); }
        });
    }, false);
    img.set_src(&src);
}

fn sr_start() {
    let els = qa(".team-list .trow,.hb-grid .hb-box");
    let sio: Rc<std::cell::RefCell<Option<web_sys::IntersectionObserver>>> = Rc::new(std::cell::RefCell::new(None));
    let s2 = sio.clone();
    let cb = Closure::wrap(Box::new(move |es: js_sys::Array, _o: web_sys::IntersectionObserver| {
        for e in es.iter() {
            let e: web_sys::IntersectionObserverEntry = e.unchecked_into();
            if e.is_intersecting() {
                add(&e.target(), "sr-in");
                if let Some(o) = s2.borrow().as_ref() { o.unobserve(&e.target()); }
            }
        }
    }) as Box<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>);
    let opts = obj(&[("threshold", JsValue::from_f64(0.2)), ("rootMargin", JsValue::from_str("0px 0px -6% 0px"))]);
    match io(cb, &opts) {
        Some(o) => { for e in &els { o.observe(e); } *sio.borrow_mut() = Some(o); }
        None => { for e in &els { add(e, "sr-in"); } }
    }
}

fn count_up() {
    if perf::reduced() { return; }
    timeout(1100, || {
        let t0 = now();
        let dur = 1700.0;
        SKILLS.with(|s| for k in s.borrow().iter() {
            style(&k.bar, "transition", &format!("width {}ms cubic-bezier(.16,1,.3,1)", dur));
            style(&k.bar, "width", &k.w);
        });
        raf_loop(move |t| {
            let q = ((t - t0) / dur).min(1.0);
            let e = if q >= 1.0 { 1.0 } else { 1.0 - 2f64.powf(-10.0 * q) };
            SKILLS.with(|s| for k in s.borrow().iter() { k.n.set_text_content(Some(&format!("{}%", (k.to * e).round()))); });
            e < 1.0
        });
    });
}

pub fn init() {
    // kỹ năng: về 0 để đếm lên khi vào trang (nội dung tĩnh vẫn đúng nếu WASM không chạy)
    let mut v = Vec::new();
    for b in qa(".sk>div") {
        let (n, bar) = match (b.query_selector(".n").ok().flatten(), b.query_selector(".bar").ok().flatten()) { (Some(n), Some(r)) => (n, r), _ => continue };
        let to = n.text_content().unwrap_or_default().trim_end_matches('%').trim().parse::<f64>().unwrap_or(0.0);
        let w = bar.dyn_ref::<web_sys::HtmlElement>().map(|h| h.style().get_property_value("width").unwrap_or_default()).unwrap_or_default();
        if !perf::reduced() { n.set_text_content(Some("0%")); style(&bar, "width", "0"); }
        v.push(Skill { n, bar, to, w });
    }
    SKILLS.with(|s| *s.borrow_mut() = v);

    clock();
    interval(1000, || { if !doc().hidden() { clock(); } });

    // ngoài màn hình → `vo` (CSS tạm dừng animation của phần tử đó)
    let cb = Closure::wrap(Box::new(move |es: js_sys::Array, _o: web_sys::IntersectionObserver| {
        for e in es.iter() { let e: web_sys::IntersectionObserverEntry = e.unchecked_into(); tog(&e.target(), "vo", !e.is_intersecting()); }
    }) as Box<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>);
    if let Some(o) = io(cb, &obj(&[("rootMargin", JsValue::from_str("80px 0px"))])) { for e in qa(".card,.hobby") { o.observe(&e); } }
}

/// Chạy một lần khi người dùng bấm "Come inside".
pub fn enter() {
    if ENTERED.with(|e| e.replace(true)) { return; }
    timeout(700, sr_start);
    timeout(4200, || add(&root(), "settled"));
    timeout(4600, perf::govern);
    count_up();
    crate::snow::start();
    crate::player::enter();
    timeout(2500, favicon_spin);
}
