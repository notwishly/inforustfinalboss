//! Helper DOM mỏng: giữ phần còn lại của crate ngắn gọn và ít phụ thuộc API web-sys.
use js_sys::{Array, Function, Reflect};
use std::{cell::{Cell, RefCell}, rc::Rc};
use wasm_bindgen::{convert::FromWasmAbi, prelude::*, JsCast};
use web_sys::{Document, Element, EventTarget, HtmlElement, Window};

pub fn win() -> Window { web_sys::window().unwrap() }
pub fn doc() -> Document { win().document().unwrap() }
pub fn root() -> Element { doc().document_element().unwrap() }
pub fn by_id(id: &str) -> Option<Element> { doc().get_element_by_id(id) }
pub fn q(s: &str) -> Option<Element> { doc().query_selector(s).ok().flatten() }
pub fn qa(s: &str) -> Vec<Element> {
    let mut v = Vec::new();
    if let Ok(l) = doc().query_selector_all(s) {
        for i in 0..l.length() { if let Some(n) = l.item(i) { if let Ok(e) = n.dyn_into::<Element>() { v.push(e); } } }
    }
    v
}
pub fn add(e: &Element, c: &str) { let _ = e.class_list().add_1(c); }
pub fn rm(e: &Element, c: &str) { let _ = e.class_list().remove_1(c); }
pub fn tog(e: &Element, c: &str, on: bool) { let _ = e.class_list().toggle_with_force(c, on); }
pub fn has(e: &Element, c: &str) -> bool { e.class_list().contains(c) }
pub fn style(e: &Element, k: &str, v: &str) {
    if let Some(h) = e.dyn_ref::<HtmlElement>() { let _ = h.style().set_property(k, v); }
}
pub fn set_hidden(e: &Element, on: bool) {
    if on { let _ = e.set_attribute("hidden", ""); } else { let _ = e.remove_attribute("hidden"); }
}
pub fn text(id: &str, s: &str) { if let Some(e) = by_id(id) { e.set_text_content(Some(s)); } }
pub fn now() -> f64 { win().performance().map(|p| p.now()).unwrap_or(0.0) }
pub fn vw() -> f64 { win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(360.0) }
pub fn vh() -> f64 { win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(640.0) }
pub fn dpr() -> f64 { win().device_pixel_ratio() }
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub fn timeout(ms: i32, f: impl FnOnce() + 'static) -> i32 {
    let cb = Closure::once_into_js(f);
    win().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), ms).unwrap_or(0)
}
pub fn clear_timeout(id: i32) { win().clear_timeout_with_handle(id); }
pub fn interval(ms: i32, f: impl FnMut() + 'static) -> i32 {
    let cb = Closure::wrap(Box::new(f) as Box<dyn FnMut()>);
    let id = win().set_interval_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms).unwrap_or(0);
    cb.forget();
    id
}
pub fn clear_interval(id: i32) { win().clear_interval_with_handle(id); }

/// Vòng rAF; closure trả `false` để dừng (và tự giải phóng).
pub fn raf_loop(mut f: impl FnMut(f64) -> bool + 'static) {
    let slot: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let s2 = slot.clone();
    *slot.borrow_mut() = Some(Closure::wrap(Box::new(move |t: f64| {
        if f(t) {
            let _ = win().request_animation_frame(s2.borrow().as_ref().unwrap().as_ref().unchecked_ref());
        } else {
            s2.borrow_mut().take();
        }
    }) as Box<dyn FnMut(f64)>));
    let _ = win().request_animation_frame(slot.borrow().as_ref().unwrap().as_ref().unchecked_ref());
}
pub fn raf_once(f: impl FnOnce() + 'static) {
    let cb = Closure::once_into_js(f);
    let _ = win().request_animation_frame(cb.unchecked_ref());
}

pub fn on<E: FromWasmAbi + 'static>(t: &EventTarget, ev: &str, f: impl FnMut(E) + 'static, passive: bool) {
    let cb = Closure::wrap(Box::new(f) as Box<dyn FnMut(E)>);
    let o = js_sys::Object::new();
    let _ = Reflect::set(&o, &"passive".into(), &passive.into());
    let _ = t.add_event_listener_with_callback_and_add_event_listener_options(ev, cb.as_ref().unchecked_ref(), o.unchecked_ref());
    cb.forget();
}

// ---- JS interop động (YouTube / SoundCloud / Spotify, JSON) ----
pub fn g(o: &JsValue, k: &str) -> JsValue { Reflect::get(o, &JsValue::from_str(k)).unwrap_or(JsValue::UNDEFINED) }
pub fn gs(o: &JsValue, k: &str) -> String { g(o, k).as_string().unwrap_or_default() }
pub fn gn(o: &JsValue, k: &str) -> f64 { g(o, k).as_f64().unwrap_or(0.0) }
pub fn gb(o: &JsValue, k: &str) -> bool { g(o, k).is_truthy() }
pub fn ga(o: &JsValue, k: &str) -> Vec<JsValue> {
    let v = g(o, k);
    if Array::is_array(&v) { Array::from(&v).iter().collect() } else { Vec::new() }
}
pub fn call(o: &JsValue, m: &str, args: &[JsValue]) -> JsValue {
    let f = g(o, m);
    match f.dyn_into::<Function>() {
        Ok(f) => { let a = Array::new(); for x in args { a.push(x); } f.apply(o, &a).unwrap_or(JsValue::UNDEFINED) }
        Err(_) => JsValue::UNDEFINED,
    }
}
pub fn set(o: &JsValue, k: &str, v: &JsValue) { let _ = Reflect::set(o, &JsValue::from_str(k), v); }
pub fn obj(pairs: &[(&str, JsValue)]) -> JsValue {
    let o = js_sys::Object::new();
    for (k, v) in pairs { let _ = Reflect::set(&o, &JsValue::from_str(k), v); }
    o.into()
}
pub fn cb1(f: impl FnMut(JsValue) + 'static) -> JsValue {
    let c = Closure::wrap(Box::new(f) as Box<dyn FnMut(JsValue)>);
    let v = c.as_ref().clone();
    c.forget();
    v
}
pub fn cb0(f: impl FnMut() + 'static) -> JsValue {
    let c = Closure::wrap(Box::new(f) as Box<dyn FnMut()>);
    let v = c.as_ref().clone();
    c.forget();
    v
}
pub fn construct(path: &[&str], args: &[JsValue]) -> Option<JsValue> {
    let mut o: JsValue = js_sys::global().into();
    for p in path { o = g(&o, p); }
    let f: Function = o.dyn_into().ok()?;
    let a = Array::new();
    for x in args { a.push(x); }
    Reflect::construct(&f, &a).ok()
}
pub fn global_has(path: &[&str]) -> bool {
    let mut o: JsValue = js_sys::global().into();
    for p in path { o = g(&o, p); if o.is_undefined() || o.is_null() { return false; } }
    true
}

thread_local! { static SEED: Cell<u32> = Cell::new(0x9e3779b9); }
pub fn rnd() -> f64 {
    SEED.with(|s| {
        let mut x = s.get() ^ (js_sys::Date::now() as u32 & 0xff);
        x ^= x << 13; x ^= x >> 17; x ^= x << 5;
        s.set(x);
        x as f64 / 4294967296.0
    })
}
pub fn parse_px(s: &str) -> f64 {
    let t: String = s.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    t.parse().unwrap_or(0.0)
}
