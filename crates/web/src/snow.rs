//! Tuyết đọng trên mép phần tử. Khác bản JS: mỗi phần tử có canvas NHỎ riêng (một dải phía trên mép),
//! cuộn cùng phần tử → không có canvas cỡ cả trang, không đo getBoundingClientRect mỗi khung,
//! chỉ vẽ lại dải đang thay đổi, và vòng rAF TỰ DỪNG khi tuyết đã đầy.
use crate::{dom::*, perf};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, PointerEvent};

const SEL: &str = ".profile,.side .card,.tile,.skills,.hb-box,.nameside,.pill,a.trow,.player";
const MELT_V: f64 = 700.0;

struct Clump { x: f64, rx: f64, ry: f64, k: f64, g: f64, dying: bool, mt: f64, ph: f64, wf: f64 }
struct Drop { x: f64, y: f64, vx: f64, vy: f64, r: f64, life: f64 }
struct Item {
    el: Element, ctx: CanvasRenderingContext2d, cv: HtmlCanvasElement,
    clumps: Vec<Clump>, t: f64, rest: f64, w: f64, rad: f64, max_h: f64,
    on: bool, dirty: bool, filled: bool, cw: u32, ch: u32, fixed: bool,
}
struct Snow {
    items: Vec<Item>, drops: Vec<Drop>, last: f64, t_show: f64, running: bool, speed: f64,
    dcv: Option<(HtmlCanvasElement, CanvasRenderingContext2d)>,
}
thread_local! { static S: RefCell<Option<Snow>> = RefCell::new(None); }

fn margin(rad: f64) -> f64 { rad * 0.85 + 2.0 }
fn target(it: &Item, w: f64) -> usize {
    let n = ((w / (it.max_h * 1.3) * 1.6).round() + 3.0) * if perf::lite() { 0.6 } else { 1.0 };
    n.round().max(0.0) as usize
}
fn prof(c: &Clump, u: f64) -> f64 {
    let b = (1.0 + (u * 3.14159).cos()) / 2.0;
    b.powf(0.72) * (1.0 + c.wf * (u * 7.0 + c.ph).sin() * (1.0 - u.abs()))
}
fn h_at(it: &Item, x: f64) -> f64 {
    let mut h: f64 = 0.0;
    for c in &it.clumps { let u = (x - c.x) / c.rx; if u * u < 1.0 { h = h.max(c.ry * c.k * prof(c, u)); } }
    h
}
fn spawn(it: &mut Item, w: f64, k: f64) {
    let m = margin(it.rad);
    let (lo, hi) = (m, w - m);
    if hi - lo < 8.0 { return; }
    let mut n = 0;
    let mut x;
    let h;
    loop {
        let rf = if !it.clumps.is_empty() && rnd() < 0.55 { Some(((rnd() * it.clumps.len() as f64) as usize).min(it.clumps.len() - 1)) } else { None };
        x = match rf { Some(i) => it.clumps[i].x + (rnd() * 2.0 - 1.0) * it.clumps[i].rx * 0.9, None => lo + rnd() * (hi - lo) };
        let h0 = h_at(it, x);
        n += 1;
        if !(h0 > it.max_h * 0.9 && n < 4) { h = h0; break; }
    }
    let ry = it.max_h.min((it.max_h * (0.35 + rnd() * 0.4)).max(h * (1.1 + rnd() * 0.3)));
    let rx = (ry * (2.1 + rnd() * 1.3)).min((hi - lo) / 2.0);
    let cx = (hi - rx).min(x).max(lo + rx);
    it.clumps.push(Clump { x: cx, rx, ry, k, g: 1.0 / (0.8 + rnd() * 0.8), dying: false, mt: 0.0, ph: rnd() * 6.28, wf: 0.02 + rnd() * 0.035 });
}

/// Trả về true nếu mục còn "hoạt động" (cần khung kế tiếp).
fn step(it: &mut Item, dt: f64, now: f64, speed: f64, drops: &mut Vec<Drop>) -> bool {
    let w = it.w;
    if perf::reduced() {
        if !it.filled { it.filled = true; it.dirty = true; for _ in 0..target(it, w) { spawn(it, w, 1.0); } }
        return false;
    }
    if it.rest > 0.0 { it.rest -= dt; }
    let mut active = it.rest > 0.0;
    let mut i = it.clumps.len();
    let (mut rect, mut rect_read) = (None::<web_sys::DomRect>, false);
    while i > 0 {
        i -= 1;
        if it.clumps[i].dying {
            if now < it.clumps[i].mt { active = true; continue; }
            it.clumps[i].k -= dt * 2.8;
            if it.on { it.dirty = true; }
            let c = &it.clumps[i];
            if it.on && c.k > 0.25 && drops.len() < 90 && rnd() < 0.02 {
                if !rect_read { rect = Some(it.el.get_bounding_client_rect()); rect_read = true; }
                if let Some(r) = &rect {
                    drops.push(Drop { x: r.left() + c.x + (rnd() * 2.0 - 1.0) * c.rx * 0.7, y: r.top() + 1.2 - c.ry * c.k * 0.3,
                        vx: (rnd() - 0.5) * 12.0, vy: 10.0 + rnd() * 30.0, r: 0.8 + rnd() * 1.3, life: 1.0 });
                }
            }
            if it.clumps[i].k <= 0.0 { it.clumps.remove(i); } else { active = true; }
        } else if it.clumps[i].k < 1.0 {
            let c = &mut it.clumps[i];
            c.k = (c.k + dt * c.g).min(1.0);
            if it.on { it.dirty = true; }
            active = true;
        }
    }
    if it.rest <= 0.0 && it.clumps.len() < target(it, w) {
        active = true;
        it.t -= dt;
        if it.t <= 0.0 {
            spawn(it, w, 0.0);
            it.t = (0.35 + rnd() * 0.7) / speed * (0.45 + 0.55 * it.max_h / 20.0);
            if it.on { it.dirty = true; }
        }
    }
    active
}

fn paint_path(ctx: &CanvasRenderingContext2d, it: &Item, base: f64, off: f64) {
    ctx.begin_path();
    for c in &it.clumps {
        let e = 1.0 - (1.0 - c.k.min(1.0)).powi(3);
        if e <= 0.01 { continue; }
        ctx.move_to(c.x - c.rx, base + off);
        for i in 1..20 {
            let u = -1.0 + 2.0 * i as f64 / 20.0;
            ctx.line_to(c.x + u * c.rx, base + off - c.ry * e * prof(c, u));
        }
        ctx.line_to(c.x + c.rx, base + off);
        ctx.close_path();
    }
}

fn paint(it: &mut Item, fade: f64, d: f64) {
    let (w, hh) = (it.w, it.max_h + 6.0);
    let (cw, ch) = ((w * d).round() as u32, (hh * d).round() as u32);
    if cw != it.cw || ch != it.ch {
        it.cw = cw; it.ch = ch;
        it.cv.set_width(cw.max(1)); it.cv.set_height(ch.max(1));
        style(it.cv.unchecked_ref(), "width", &format!("{}px", w));
        style(it.cv.unchecked_ref(), "height", &format!("{}px", hh));
    }
    let ctx = &it.ctx;
    let _ = ctx.set_transform(d, 0.0, 0.0, d, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, w, hh);
    if it.clumps.is_empty() { return; }
    ctx.set_global_alpha(fade);
    let (base, h) = (hh - 3.0 + 1.2, it.max_h + 3.0);
    ctx.save();
    ctx.begin_path();
    ctx.rect(0.0, base - h, w, h + 1.0);
    ctx.clip();
    let g = ctx.create_linear_gradient(0.0, base - h, 0.0, base + 1.0);
    let _ = g.add_color_stop(0.0, "#ffffff");
    let _ = g.add_color_stop(1.0, "#d6e8fa");
    paint_path(ctx, it, base, 1.4);
    let shade = JsValue::from_str("rgba(150,192,238,.5)");
    ctx.set_fill_style(&shade);
    ctx.set_stroke_style(&shade);
    ctx.set_line_width(1.6);
    ctx.set_line_join("round");
    ctx.fill();
    ctx.stroke();
    paint_path(ctx, it, base, 0.0);
    ctx.set_fill_style(&g);
    ctx.fill();
    ctx.restore();
}

fn paint_drops(s: &mut Snow, dt: f64, fade: f64) {
    if s.drops.is_empty() {
        if let Some((cv, _)) = s.dcv.take() { cv.remove(); }
        return;
    }
    if s.dcv.is_none() {
        if let Some(cv) = doc().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok()) {
            cv.set_width(vw() as u32); cv.set_height(vh() as u32);
            let _ = cv.set_attribute("style", "position:fixed;inset:0;width:100%;height:100%;pointer-events:none;z-index:6");
            if let Some(b) = doc().body() { let _ = b.append_child(&cv); }
            if let Some(ctx) = cv.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok()) { s.dcv = Some((cv, ctx)); }
        }
    }
    if let Some((_, ctx)) = &s.dcv {
        ctx.clear_rect(0.0, 0.0, vw(), vh());
        ctx.set_fill_style(&JsValue::from_str("rgb(205,230,255)"));
        let mut k = s.drops.len();
        while k > 0 {
            k -= 1;
            let d = &mut s.drops[k];
            d.vy += 260.0 * dt; d.x += d.vx * dt; d.y += d.vy * dt; d.life -= dt * 1.6;
            if d.life <= 0.0 { s.drops.remove(k); continue; }
            ctx.set_global_alpha(fade * d.life.min(1.0) * 0.85);
            ctx.begin_path();
            let _ = ctx.arc(d.x, d.y, d.r, 0.0, 6.2832);
            ctx.fill();
        }
    }
}

fn tick(now: f64) -> bool {
    S.with(|cell| {
        let mut guard = cell.borrow_mut();
        let s = match guard.as_mut() { Some(s) => s, None => return false };
        if !has(&root(), "in") { s.running = false; return false; }
        let thr = if perf::lite() { 66.0 } else { 30.0 };
        if now - s.last < thr { return true; }
        let dt = ((now - s.last) / 1000.0).min(0.1);
        s.last = now;
        if s.t_show == 0.0 { s.t_show = now; }
        let fade = ((now - s.t_show - 1500.0) / 1500.0).max(0.0).min(1.0);
        if fade <= 0.0 || has(&root(), "rs") { return true; }
        let d = dpr().min(if perf::lite() { 1.0 } else { 2.0 });
        let mut active = fade < 1.0;
        let speed = s.speed;
        let mut drops = std::mem::take(&mut s.drops);
        for it in s.items.iter_mut() {
            if it.w < 20.0 { continue; }
            if step(it, dt, now, speed, &mut drops) { active = true; }
            if it.on && (it.dirty || fade < 1.0) { it.dirty = false; paint(it, fade, d); }
        }
        s.drops = drops;
        if !s.drops.is_empty() { active = true; }
        paint_drops(s, dt, fade);
        if !active { s.running = false; }
        active
    })
}

fn wake() {
    let go = S.with(|c| match c.borrow_mut().as_mut() { Some(s) if !s.running => { s.running = true; true } _ => false });
    if go { raf_loop(tick); }
}

fn measure() {
    S.with(|c| {
        if let Some(s) = c.borrow_mut().as_mut() {
            for it in s.items.iter_mut() {
                let h: Option<&HtmlElement> = it.el.dyn_ref();
                let w = h.map(|h| h.offset_width() as f64).unwrap_or(0.0);
                if (w - it.w).abs() > 0.5 {
                    if it.w > 0.0 {
                        let m = margin(it.rad);
                        it.clumps.retain(|c| c.x - c.rx >= m - 1.0 && c.x + c.rx <= w - m + 1.0);
                    }
                    it.w = w; it.dirty = true;
                }
            }
        }
    });
    wake();
}

pub fn init() {
    let cfg = &config::CONFIG;
    if !cfg.snow { return; }
    let mut items = Vec::new();
    for el in qa(SEL) {
        let canvas = match doc().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok()) { Some(c) => c, None => continue };
        let ctx = match canvas.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok()) { Some(c) => c, None => continue };
        let _ = canvas.set_attribute("class", "sc");
        let _ = canvas.set_attribute("aria-hidden", "true");
        let m = |s: &str| el.matches(s).unwrap_or(false);
        let big = m(".profile,.side .card,.tile,.skills");
        let max_h = if big { if m(".tile") { 10.0 } else { 12.0 } } else if m(".hb-box") { 11.0 } else if m(".pill,.nameside") { 7.0 } else if m(".player") { 8.0 } else { 4.5 };
        let rad = win().get_computed_style(&el).ok().flatten().and_then(|c| c.get_property_value("border-top-left-radius").ok()).map(|s| parse_px(&s)).unwrap_or(0.0);
        let h = max_h + 6.0;
        let _ = canvas.set_attribute("style", &format!("left:-1px;bottom:calc(100% - 3px);width:0;height:{}px", h));
        let _ = el.append_child(&canvas);
        let fixed = el.id() == "player";
        let n = items.len();
        let _ = el.set_attribute("data-sn", &n.to_string());
        items.push(Item { el, ctx, cv: canvas, clumps: Vec::new(), t: rnd(), rest: 0.0, w: 0.0, rad, max_h, on: fixed, dirty: true, filled: false, cw: 0, ch: 0, fixed });
    }
    S.with(|c| *c.borrow_mut() = Some(Snow { items, drops: Vec::new(), last: 0.0, t_show: 0.0, running: false, speed: cfg.snow_speed as f64, dcv: None }));

    // hiển thị theo viewport (IntersectionObserver) thay vì đo rect mỗi khung
    let io_cb = Closure::wrap(Box::new(move |es: js_sys::Array, _o: web_sys::IntersectionObserver| {
        S.with(|c| {
            if let Some(s) = c.borrow_mut().as_mut() {
                for e in es.iter() {
                    let e: web_sys::IntersectionObserverEntry = e.unchecked_into();
                    let t = e.target();
                    if let Some(i) = t.get_attribute("data-sn").and_then(|v| v.parse::<usize>().ok()) {
                        if let Some(it) = s.items.get_mut(i) { if !it.fixed { it.on = e.is_intersecting(); if it.on { it.dirty = true; } } }
                    }
                }
            }
        });
        wake();
    }) as Box<dyn FnMut(js_sys::Array, web_sys::IntersectionObserver)>);
    let opts = obj(&[("rootMargin", JsValue::from_str("60px 0px 60px 0px"))]);
    if let Ok(io) = web_sys::IntersectionObserver::new_with_options(io_cb.as_ref().unchecked_ref(), opts.unchecked_ref()) {
        for e in qa("[data-sn]") { io.observe(&e); }
    }
    io_cb.forget();

    // đổi kích thước phần tử → đo lại (gộp)
    let t = Rc::new(std::cell::Cell::new(0));
    let ro_cb = Closure::wrap(Box::new(move |_: js_sys::Array, _: web_sys::ResizeObserver| {
        clear_timeout(t.get());
        t.set(timeout(60, measure));
    }) as Box<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>);
    if let Ok(ro) = web_sys::ResizeObserver::new(ro_cb.as_ref().unchecked_ref()) { for e in qa("[data-sn]") { ro.observe(&e); } }
    ro_cb.forget();
    perf::subscribe(|| { S.with(|c| if let Some(s) = c.borrow_mut().as_mut() { for it in s.items.iter_mut() { it.dirty = true; it.cw = 0; } }); measure(); });

    // chạm/nhấn → tuyết tan dần từ điểm bấm
    on(doc().as_ref(), "pointerdown", |e: PointerEvent| {
        let t = match e.target().and_then(|t| t.dyn_into::<Element>().ok()) { Some(t) => t, None => return };
        let t = match t.closest(SEL).ok().flatten() { Some(t) => t, None => return };
        let i = match t.get_attribute("data-sn").and_then(|v| v.parse::<usize>().ok()) { Some(i) => i, None => return };
        let x0 = e.client_x() as f64 - t.get_bounding_client_rect().left();
        let now = crate::dom::now();
        S.with(|c| {
            if let Some(s) = c.borrow_mut().as_mut() {
                if let Some(it) = s.items.get_mut(i) {
                    if it.clumps.is_empty() { return; }
                    if perf::reduced() { it.clumps.clear(); it.dirty = true; return; }
                    for cl in it.clumps.iter_mut() { cl.dying = true; cl.mt = now + (cl.x - x0).abs() / MELT_V * 1000.0; }
                    it.rest = 2.0 + it.w / MELT_V;
                }
            }
        });
        wake();
    }, true);
}

/// Gọi khi người dùng vào trang: đo kích thước rồi chạy vòng tuyết.
pub fn start() {
    S.with(|c| if let Some(s) = c.borrow_mut().as_mut() { s.t_show = 0.0; s.last = 0.0; });
    measure();
    // các phần tử còn đang trượt vào (rv) nên đo lại vài lần đầu
    for ms in [400, 1200, 2600] { timeout(ms, measure); }
}
