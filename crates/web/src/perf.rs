//! Bậc hiệu năng (Full → Lite → Ultra) + bộ điều tiết đo FPS thật; thông báo cho các module.
use crate::dom::*;
use std::{cell::{Cell, RefCell}, rc::Rc};

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Tier { Full = 0, Lite = 1, Ultra = 2 }

thread_local! {
    static TIER: Cell<Tier> = Cell::new(Tier::Full);
    static REDUCED: Cell<bool> = Cell::new(false);
    static SUBS: RefCell<Vec<Rc<dyn Fn()>>> = RefCell::new(Vec::new());
}
pub fn tier() -> Tier { TIER.with(|t| t.get()) }
pub fn lite() -> bool { tier() >= Tier::Lite }
pub fn reduced() -> bool { REDUCED.with(|r| r.get()) }
/// Đăng ký callback chạy khi đổi bậc hoặc khi resize xong.
pub fn subscribe(f: impl Fn() + 'static) { SUBS.with(|s| s.borrow_mut().push(Rc::new(f))); }
pub fn notify() {
    let v: Vec<Rc<dyn Fn()>> = SUBS.with(|s| s.borrow().clone());
    for f in v { f(); }
}
fn forced() -> Option<char> {
    let s = win().location().search().unwrap_or_default();
    s.find("lite=").and_then(|i| s[i + 5..].chars().next())
}

pub fn init() {
    let h = root();
    let t = if has(&h, "ultra") { Tier::Ultra } else if has(&h, "lite") { Tier::Lite } else { Tier::Full };
    TIER.with(|c| c.set(t));
    if let Ok(Some(m)) = win().match_media("(prefers-reduced-motion: reduce)") { REDUCED.with(|r| r.set(m.matches())); }

    // cuộn: tạm dừng hiệu ứng nặng
    let timer = Rc::new(Cell::new(0));
    let t2 = timer.clone();
    on(win().as_ref(), "scroll", move |_: web_sys::Event| {
        let h = root();
        add(&h, "scrolling");
        clear_timeout(t2.get());
        t2.set(timeout(140, || rm(&root(), "scrolling")));
    }, true);

    // resize: tắt transition/canvas tuyết trong lúc kéo, báo khi xong
    let (w0, t3) = (Rc::new(Cell::new(vw())), Rc::new(Cell::new(0)));
    on(win().as_ref(), "resize", move |_: web_sys::Event| {
        if (vw() - w0.get()).abs() < 1.0 { return; }
        w0.set(vw());
        add(&root(), "rs");
        clear_timeout(t3.get());
        t3.set(timeout(220, || { rm(&root(), "rs"); notify(); }));
    }, true);
}

pub fn raise(to: Tier) {
    if to <= tier() { return; }
    TIER.with(|c| c.set(to));
    let h = root();
    add(&h, "lite");
    if to == Tier::Ultra { add(&h, "ultra"); }
    notify();
}

fn sample(n: u32, done: impl FnOnce(f64) + 'static) {
    let (mut done, mut cnt, mut sum, mut k, mut prev) = (Some(done), 0u32, 0.0f64, 0u32, 0.0f64);
    raf_loop(move |t| {
        if prev > 0.0 { let d = t - prev; if d < 250.0 { sum += d; k += 1; } }
        prev = t;
        cnt += 1;
        if cnt < n { return true; }
        if k >= 25 { if let Some(f) = done.take() { f(sum / k as f64); } }
        false
    });
}

/// Đo ~50 khung sau khi vào trang; trung bình quá chậm → hạ bậc (Full→Lite→Ultra).
pub fn govern() {
    if tier() == Tier::Ultra || forced() == Some('0') { return; }
    sample(50, |avg| {
        if avg > if lite() { 55.0 } else { 40.0 } {
            if lite() { raise(Tier::Ultra); } else { raise(Tier::Lite); timeout(2500, govern); }
        }
    });
}
