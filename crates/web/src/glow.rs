//! Ánh sáng theo con trỏ trên viền kính. Mọi sự kiện chỉ ghi vị trí; đo/ghi CSS gộp trong MỘT vòng rAF
//! (đọc rect trước, ghi sau) và vòng này tự dừng khi con trỏ đứng yên.
use crate::{dom::*, perf};
use std::cell::RefCell;
use wasm_bindgen::JsCast;
use web_sys::{Element, PointerEvent, TouchEvent};

const GLOW: &str = ".pill,a.trow,.play,.btn,.pn,.hb-box,.dash .ic,.nameside,.card,.player,#mhost,.vbox";
const ON_LIST: &str = ".pill.on,a.trow.on,.play.on,.btn.on,.pn.on,.hb-box.on,.dash .ic.on,.nameside.on,.card.on,.player.on";
const BIG: &str = ".card,.player,#mhost";

#[derive(Default)]
struct G { x: f64, y: f64, tx: f64, ty: f64, k: f64 }
#[derive(Default)]
struct St {
    gl: Vec<G>,
    lit: Vec<Element>,
    ptr: Option<(f64, f64, Option<Element>, bool)>, // x, y, target (None = elementFromPoint), touch
    running: bool,
}
thread_local! { static S: RefCell<St> = RefCell::new(St::default()); }

fn chain(t: &Element) -> Vec<Element> {
    let (mut v, mut cur) = (Vec::new(), Some(t.clone()));
    while let Some(n) = cur {
        match n.closest(GLOW).ok().flatten() {
            Some(c) => { cur = c.parent_element(); v.push(c); }
            None => break,
        }
    }
    v
}
fn clamp(v: f64, a: f64, b: f64) -> f64 { v.max(a).min(b) }

fn clear_all() {
    S.with(|s| {
        let mut s = s.borrow_mut();
        for e in s.lit.drain(..) { rm(&e, "lit"); rm(&e, "on"); }
        s.ptr = None;
    });
}
fn kick() {
    let go = S.with(|s| { let mut s = s.borrow_mut(); if s.running { false } else { s.running = true; true } });
    if go { raf_loop(tick); }
}

fn tick(_t: f64) -> bool {
    if perf::tier() == perf::Tier::Ultra { S.with(|s| s.borrow_mut().running = false); return false; }
    let again = S.with(|s| {
        let mut s = s.borrow_mut();
        let (px, py, tgt, touch) = match s.ptr.clone() { Some(p) => p, None => { s.running = false; return false; } };
        let target = match tgt {
            Some(t) if !touch => Some(t),
            _ => doc().element_from_point(px as f32, py as f32),
        };
        let ch = target.map(|t| chain(&t)).unwrap_or_default();
        // gỡ phần tử không còn trong chuỗi
        let old: Vec<Element> = s.lit.drain(..).collect();
        for e in &old { if !ch.iter().any(|c| c == e) { rm(e, "lit"); rm(e, "on"); } }
        let mut moving = false;
        let mut keep = Vec::new();
        // ĐỌC: rect của cả chuỗi
        let rects: Vec<_> = ch.iter().map(|e| e.get_bounding_client_rect()).collect();
        // GHI
        for (i, e) in ch.iter().enumerate() {
            let r = &rects[i];
            let idx = match e.get_attribute("data-g").and_then(|v| v.parse::<usize>().ok()) {
                Some(i) => i,
                None => { s.gl.push(G::default()); let n = s.gl.len() - 1; let _ = e.set_attribute("data-g", &n.to_string()); n }
            };
            let big = e.matches(BIG).unwrap_or(false);
            if !has(e, "lit") {
                let (w, h) = (r.width(), r.height());
                let (lx, ly) = if big { (clamp(w * 0.6, 170.0, 280.0), clamp(h * 0.6, 150.0, 240.0)) } else { (clamp(w * 0.9, 56.0, 130.0), (h * 1.15).max(44.0)) };
                style(e, "--lx", &format!("{:.0}px", lx));
                style(e, "--ly", &format!("{:.0}px", ly));
                let g = &mut s.gl[idx];
                g.x = px - r.left(); g.y = py - r.top(); g.k = if big { 0.3 } else { 0.34 };
                add(e, "lit");
            }
            let g = &mut s.gl[idx];
            g.tx = px - r.left(); g.ty = py - r.top();
            g.x += (g.tx - g.x) * g.k; g.y += (g.ty - g.y) * g.k;
            if (g.tx - g.x).abs() > 0.4 || (g.ty - g.y).abs() > 0.4 { moving = true; }
            style(e, "--mx", &format!("{:.1}px", g.x));
            style(e, "--my", &format!("{:.1}px", g.y));
            if e.matches(".card,.player,#mhost,.vbox").unwrap_or(false) {
                let a = (g.x - r.width() / 2.0).atan2(-(g.y - r.height() / 2.0)).to_degrees();
                style(e, "--sa", &format!("{:.1}deg", a));
            }
            keep.push(e.clone());
        }
        s.lit = keep;
        // dừng vòng khi đã tới đích và con trỏ không còn trên phần tử nào
        if !moving { s.running = false; }
        moving
    });
    again
}

pub fn init() {
    let d = doc();
    let et: &web_sys::EventTarget = d.as_ref();
    on(et, "pointermove", |e: PointerEvent| {
        if e.pointer_type() == "touch" || root().class_list().contains("scrolling") { return; }
        let t = e.target().and_then(|t| t.dyn_into::<Element>().ok());
        S.with(|s| s.borrow_mut().ptr = Some((e.client_x() as f64, e.client_y() as f64, t, false)));
        kick();
    }, true);
    on(et, "pointerdown", |e: PointerEvent| {
        if e.pointer_type() == "touch" { return; }
        let t = e.target().and_then(|t| t.dyn_into::<Element>().ok());
        if let Some(t) = &t { if let Some(c) = chain(t).first() { add(c, "on"); } }
        S.with(|s| s.borrow_mut().ptr = Some((e.client_x() as f64, e.client_y() as f64, t, false)));
        kick();
    }, true);
    for ev in ["pointerup", "pointercancel"] {
        on(et, ev, |_: PointerEvent| { for e in qa(ON_LIST) { rm(&e, "on"); } }, true);
    }
    on(et, "pointerout", |e: PointerEvent| { if e.pointer_type() != "touch" && e.related_target().is_none() { clear_all(); } }, true);
    on(win().as_ref(), "blur", |_: web_sys::Event| clear_all(), true);
    // cảm ứng: chỉ phát sáng khi chạm giữ, không đo khi đang cuộn
    for ev in ["touchstart", "touchmove"] {
        on(et, ev, |e: TouchEvent| {
            if root().class_list().contains("scrolling") { return; }
            if let Some(t) = e.touches().get(0) {
                S.with(|s| s.borrow_mut().ptr = Some((t.client_x() as f64, t.client_y() as f64, None, true)));
                kick();
            }
        }, true);
    }
    for ev in ["touchend", "touchcancel"] { on(et, ev, |_: TouchEvent| clear_all(), true); }
}
