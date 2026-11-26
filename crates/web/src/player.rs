//! Trình phát nhạc: file, YouTube, SoundCloud, Spotify. Cùng hành vi bản JS (tự phát sau "Come inside",
//! panel nhúng khi trình duyệt chặn autoplay, âm lượng, chuyển bài, marquee tiêu đề).
use crate::{dom::*, perf};
use config::CONFIG;
use js_sys::Function;
use std::{cell::{Cell, RefCell}, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlAudioElement, HtmlElement, HtmlInputElement, PointerEvent};

const PLAY: &str = r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.5v13a1 1 0 0 0 1.5.86l10.5-6.5a1 1 0 0 0 0-1.72L9.5 4.64A1 1 0 0 0 8 5.5z"/></svg>"#;
const PAUSE: &str = r#"<svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1.3"/><rect x="14" y="5" width="4" height="14" rx="1.3"/></svg>"#;
const VICO: &str = r#"<path class="vsp" d="M4 9v6h4l5 4V5L8 9z" fill="currentColor" stroke="none"/><path class="vw vw1" d="M16 9a4 4 0 0 1 0 6"/><path class="vw vw2" d="M18.5 6.5a8 8 0 0 1 0 11"/><path class="vx" d="m16 9 5 6m0-6-5 6" pathLength="1"/>"#;

type PosCb = Rc<dyn Fn(u32, u32)>;
#[derive(Clone)]
struct Eng {
    play: Rc<dyn Fn()>, pause: Rc<dyn Fn()>, next: Option<Rc<dyn Fn()>>, prev: Option<Rc<dyn Fn()>>, restart: Rc<dyn Fn()>,
    pos: Rc<dyn Fn(PosCb)>, vol: Option<Rc<dyn Fn(f64)>>, nolist: bool, load_uri: Option<Rc<dyn Fn(String, String)>>,
}
enum Music { Sp(String, String), Yt(Option<String>, Option<String>), Sc(String), File(String), Bad }

struct P {
    qs: Vec<String>, qi: usize, gen: u32, playing: bool, want: bool, muted: bool, vol: f64, shown: f64, vanim: u32,
    auto_opened: bool, href: String, tdir: i32, eng: Option<Eng>, hint: i32, vt: i32, step_t: i32, hover: i32,
    sp_api: Option<JsValue>, key: String, cover: String, audio: Option<HtmlAudioElement>,
}
thread_local! { static S: RefCell<Option<P>> = RefCell::new(None); }
fn with<R>(f: impl FnOnce(&mut P) -> R) -> R { S.with(|s| f(s.borrow_mut().as_mut().expect("player"))) }

fn set_disabled(e: &Element, on: bool) { if on { let _ = e.set_attribute("disabled", ""); } else { let _ = e.remove_attribute("disabled"); } }
fn reflow(e: &Element) { if let Some(h) = e.dyn_ref::<HtmlElement>() { let _ = h.offset_width(); } }
fn swap(el: &Element, c: &str) {
    if perf::reduced() { return; }
    style(el, "--td", &with(|s| s.tdir).to_string());
    rm(el, c); reflow(el); add(el, c);
}
fn trk() -> Option<Element> { by_id("mTitle").and_then(|e| e.parent_element()) }

fn prog(f: f64) { if let Some(e) = by_id("pfill") { style(&e, "width", &format!("{:.1}%", f.max(0.0).min(1.0) * 100.0)); } }
fn cover(u: &str) {
    let im = match by_id("pimg") { Some(i) => i, None => return };
    if u.is_empty() { set_hidden(&im, true); let _ = im.remove_attribute("src"); return; }
    if with(|s| { let ch = s.cover != u; s.cover = u.to_string(); ch }) { swap(&im, "cin"); }
    let _ = im.set_attribute("src", u);
    set_hidden(&im, false);
}
fn ui(p: bool) {
    let (ch, auto) = with(|s| { let ch = s.playing != p; s.playing = p; (ch, s.auto_opened) });
    if let Some(pl) = by_id("player") { tog(&pl, "playing", p); }
    if ch { if let Some(b) = by_id("play") { b.set_inner_html(if p { PAUSE } else { PLAY }); } }
    if p {
        clear_timeout(with(|s| s.hint));
        if auto { timeout(1200, || { if with(|s| s.playing) { panel(false, "", false); } }); }
    }
}

fn mq(id: &str, t: &str) {
    let el = match by_id(id) { Some(e) => e, None => return };
    let _ = el.set_attribute("data-t", t);
    el.set_text_content(Some(t));
    rm(&el, "mq");
    let _ = el.unchecked_ref::<HtmlElement>().style().remove_property("--mqd");
    if t.is_empty() || perf::reduced() { return; }
    let t = t.to_string();
    raf_once(move || {
        if el.get_attribute("data-t").as_deref() != Some(t.as_str()) { return; }
        if el.client_width() == 0 || el.scroll_width() <= el.client_width() + 1 { return; }
        let h = esc(&t);
        el.set_inner_html(&format!(r#"<span class="mq-in"><span>{h}</span><span aria-hidden="true">{h}</span></span>"#));
        add(&el, "mq");
        let w = el.query_selector(".mq-in > span").ok().flatten().and_then(|s| s.dyn_into::<HtmlElement>().ok()).map(|s| s.offset_width() as f64).unwrap_or(0.0);
        style(&el, "--mqd", &format!("{:.1}s", (w / 36.0).max(6.0)));
    });
}
fn meta(t: &str, a: &str) {
    let title = if !CONFIG.music_title.is_empty() { CONFIG.music_title } else { t };
    let artist = if !CONFIG.music_artist.is_empty() { CONFIG.music_artist } else { a };
    let k = format!("{}|{}", title, artist);
    if with(|s| { let ch = s.key != k; s.key = k; ch }) { if let Some(t) = trk() { swap(&t, "tin"); } }
    mq("mTitle", if title.is_empty() { "Đang tải…" } else { title });
    mq("mArtist", artist);
}
fn fail(t: &str, a: &str, href: &str) {
    meta(t, a);
    with(|s| s.href = href.to_string());
    if let Some(t) = trk() { tog(&t, "lnk", !href.is_empty()); }
    ui(false);
}

fn load_script(src: &str, cb: Option<Box<dyn FnOnce()>>) {
    let el = match doc().create_element("script") { Ok(e) => e, Err(_) => return };
    let _ = el.set_attribute("src", src);
    let _ = el.set_attribute("async", "");
    if let Some(cb) = cb {
        let cb = RefCell::new(Some(cb));
        on(el.as_ref(), "load", move |_: Event| { if let Some(f) = cb.borrow_mut().take() { f(); } }, false);
    }
    if let Some(h) = doc().head() { let _ = h.append_child(&el); }
}
fn ghost() -> JsValue {
    let el = doc().create_element("div").unwrap();
    if let Some(b) = by_id("mbody") { let _ = b.append_child(&el); }
    el.into()
}

fn place_host() {
    let (h, pl, tg) = match (by_id("mhost"), by_id("player"), by_id("mtog")) { (Some(h), Some(p), Some(t)) => (h, p, t), _ => return };
    let cw = root().client_width() as f64;
    let poff = pl.unchecked_ref::<HtmlElement>().offset_width() as f64;
    let mw = (cw * 0.92).min(poff.max(300.0)).round();
    let t = tg.get_bounding_client_rect();
    style(&h, "--ph", &format!("{}px", pl.unchecked_ref::<HtmlElement>().offset_height()));
    style(&h, "--mw", &format!("{}px", mw));
    if t.width() > 0.0 { style(&h, "--mo", &format!("{:.1}px", (t.left() + t.width() / 2.0 - (cw - mw) / 2.0).max(0.0).min(mw))); }
    let pr = pl.get_bounding_client_rect();
    if t.height() > 0.0 && pr.height() > 0.0 {
        let hh = h.unchecked_ref::<HtmlElement>().offset_height() as f64;
        style(&h, "--moy", &format!("{:.1}px", (hh + (t.top() + t.height() / 2.0 - (pr.top() - 14.0))).max(0.0)));
    }
}
fn panel(on: bool, hint: &str, auto: bool) {
    let (h, tg) = match (by_id("mhost"), by_id("mtog")) { (Some(h), Some(t)) => (h, t), _ => return };
    if on { text("mhint", hint); place_host(); }
    tog(&h, "open", on); tog(&tg, "on", on);
    let _ = tg.set_attribute("aria-expanded", if on { "true" } else { "false" });
    let _ = h.set_attribute("aria-hidden", if on { "false" } else { "true" });
    with(|s| s.auto_opened = on && auto);
}
fn watch_start() {
    clear_timeout(with(|s| s.hint));
    let id = timeout(3000, || {
        if !with(|s| s.playing || !s.href.is_empty()) { panel(true, "Trình duyệt hoặc nền tảng chưa cho tự phát. Hãy bấm nút phát ngay trong khung này.", true); }
    });
    with(|s| s.hint = id);
}

// ---------- âm lượng ----------
fn master_vol(v: f64) {
    for m in qa("audio,video") {
        if let Some(m) = m.dyn_ref::<web_sys::HtmlMediaElement>() { let _ = m.set_volume(v); m.set_muted(v == 0.0); }
    }
}
fn out_vol(v: f64) {
    if let Some(f) = with(|s| s.eng.as_ref().and_then(|e| e.vol.clone())) { f(v); }
    master_vol(v);
}
fn paint_vol(x: f64) {
    if let Some(r) = by_id("vrange") {
        if let Some(i) = r.dyn_ref::<HtmlInputElement>() { i.set_value(&format!("{}", (x * 100.0).round())); }
        style(&r, "--p", &format!("{:.1}%", x * 100.0));
    }
    text("vpct", &format!("{}%", (x * 100.0).round()));
}
fn nocan(b: bool) {
    if let Some(p) = by_id("player") { tog(&p, "nocan", b); }
    if let Some(p) = by_id("vslide") { tog(&p, "nocan", b); }
}
fn apply_vol(anim: bool) {
    let (v, from, can) = with(|s| (if s.muted { 0.0 } else { s.vol }, s.shown, s.eng.as_ref().map(|e| e.vol.is_some()).unwrap_or(true)));
    if let Some(r) = by_id("vrange") { set_disabled(&r, !can); }
    if let Some(b) = by_id("vbtn") { set_disabled(&b, false); }
    nocan(!can);
    if let Some(i) = by_id("vico") { let _ = i.set_attribute("data-s", if v == 0.0 { "off" } else if v < 0.5 { "lo" } else { "hi" }); }
    for id in ["vol", "vslide"] { if let Some(e) = by_id(id) { tog(&e, "muted", v == 0.0); } }
    let id = with(|s| { s.vanim += 1; s.vanim });
    if !anim || perf::reduced() || (v - from).abs() < 0.005 {
        with(|s| s.shown = v); paint_vol(v); out_vol(v); place_vol(); return;
    }
    let (t0, d) = (now(), (260.0 + (v - from).abs() * 420.0).min(560.0));
    raf_loop(move |t| {
        if with(|s| s.vanim) != id { return false; }
        let k = ((t - t0) / d).min(1.0);
        let sh = from + (v - from) * (1.0 - (1.0 - k).powi(3));
        with(|s| s.shown = sh); paint_vol(sh); out_vol(sh);
        if k < 1.0 { true } else { with(|s| s.shown = v); false }
    });
}
fn place_vol() {
    let (sl, b, pl) = match (by_id("vslide"), by_id("vbtn"), by_id("player")) { (Some(s), Some(b), Some(p)) => (s, b, p), _ => return };
    let bx = match sl.first_element_child() { Some(b) => b, None => return };
    let (pr, br) = (pl.get_bounding_client_rect(), b.get_bounding_client_rect());
    if pr.width() == 0.0 { return; }
    let w = bx.unchecked_ref::<HtmlElement>().offset_width() as f64;
    let (cx, ins) = (br.left() + br.width() / 2.0, 8.0);
    let (lo, hi) = (pr.left() + ins, pr.right() - ins - w);
    let left = if hi < lo { pr.left() + (pr.width() - w) / 2.0 } else { (cx - w / 2.0).min(hi).max(lo) };
    style(&sl, "--vl", &format!("{:.1}px", left));
    let pb = win().get_computed_style(&pl).ok().flatten().and_then(|c| c.get_property_value("bottom").ok()).map(|s| parse_px(&s)).unwrap_or(24.0);
    style(&sl, "--vb", &format!("{:.1}px", pb + (pr.bottom() - br.top())));
    style(&sl, "--vo", &format!("{:.1}px", cx - left));
}
fn pulse(e: &Element, c: &'static str) {
    rm(e, c); reflow(e); add(e, c);
    let e2 = e.clone();
    timeout(650, move || rm(&e2, c));
}
fn close_vol() { for id in ["vol", "vslide"] { if let Some(e) = by_id(id) { rm(&e, "open"); } } }
fn v_tick(ms: i32) {
    clear_timeout(with(|s| s.vt));
    let id = timeout(ms, || {
        let focused = by_id("vslide").map(|s| doc().active_element().map(|a| s.contains(Some(a.unchecked_ref::<web_sys::Node>()))).unwrap_or(false)).unwrap_or(false);
        if with(|s| s.hover) > 0 || focused { v_tick(1500); } else { close_vol(); }
    });
    with(|s| s.vt = id);
}
fn open_vol() { place_vol(); for id in ["vol", "vslide"] { if let Some(e) = by_id(id) { add(&e, "open"); } } v_tick(4000); }

// ---------- điều khiển / engine ----------
fn ready(e: Eng, g: u32) {
    if with(|s| s.gen) != g { return; }
    with(|s| s.eng = Some(e.clone()));
    apply_vol(false);
    refresh_nav();
    if with(|s| s.want) { (e.play)(); }
}
fn refresh_nav() {
    if let Some(e) = with(|s| s.eng.clone()) {
        let len = with(|s| s.qs.len());
        let nolist = e.nolist;
        (e.pos)(Rc::new(move |_i, n| { if let Some(b) = by_id("next") { set_disabled(&b, !(len > 1 || n > 1 || nolist)); } }));
    }
}
fn teardown() {
    let a = with(|s| { s.gen += 1; s.eng = None; s.href.clear(); s.audio.take() });
    clear_timeout(with(|s| s.hint));
    if let Some(t) = trk() { rm(&t, "lnk"); }
    if let Some(a) = a { let _ = a.pause(); a.set_src(""); }
    if let Some(h) = by_id("mbody") {
        let kids = h.children();
        let mut rmv = Vec::new();
        for i in 0..kids.length() { if let Some(c) = kids.item(i) { if c.id() != "mhint" && c.id() != "mhead" { rmv.push(c); } } }
        for c in rmv { c.remove(); }
    }
    panel(false, "", false); ui(false); prog(0.0); cover("");
}

fn parse_music(u: &str) -> Music {
    let u = u.trim();
    let ok = |t: &str| ["track", "album", "playlist", "episode", "show", "artist"].contains(&t);
    let parts: Vec<&str> = u.split(':').collect();
    if parts.len() == 3 && parts[0] == "spotify" && ok(parts[1]) && !parts[2].is_empty() && parts[2].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Music::Sp(parts[1].into(), parts[2].into());
    }
    let base = win().location().href().unwrap_or_default();
    let url = match web_sys::Url::new_with_base(u, &base) { Ok(q) => q, Err(_) => return Music::File(u.into()) };
    let mut h = url.hostname();
    for p in ["www.", "m.", "music."] { if let Some(r) = h.strip_prefix(p) { h = r.to_string(); break; } }
    let path = url.pathname();
    let idch = |s: &str| -> String { s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect() };
    if h == "youtu.be" || h == "youtube.com" || h == "youtube-nocookie.com" {
        let sp = url.search_params();
        let mut v = if h == "youtu.be" { Some(idch(path.trim_start_matches('/').split('/').next().unwrap_or(""))) } else { sp.get("v") };
        if v.as_deref().map(|x| x.is_empty()).unwrap_or(true) {
            let segs: Vec<&str> = path.split('/').collect();
            v = segs.windows(2).find(|w| ["shorts", "embed", "live", "v"].contains(&w[0])).map(|w| idch(w[1]));
        }
        let v = v.filter(|x| !x.is_empty());
        if let Some(l) = sp.get("list") { if !l.is_empty() && !l.starts_with("RD") { return Music::Yt(None, Some(l)); } }
        return match v { Some(v) => Music::Yt(Some(v), None), None => Music::Bad };
    }
    if h == "soundcloud.com" || h.ends_with(".soundcloud.com") { return Music::Sc(u.into()); }
    if h == "open.spotify.com" {
        let segs: Vec<&str> = path.split('/').collect();
        if let Some(w) = segs.windows(2).find(|w| ok(w[0])) { let id = idch(w[1]).replace('-', ""); if !id.is_empty() { return Music::Sp(w[0].into(), id); } }
    }
    Music::File(u.into())
}

fn load(i: usize) {
    teardown();
    let src = with(|s| { s.qi = i; s.qs[i].clone() });
    let mo = parse_music(&src);
    let is_file = matches!(mo, Music::File(_));
    if let Some(h) = by_id("mhost") { set_hidden(&h, is_file); }
    if let Some(t) = by_id("mtog") { set_hidden(&t, is_file); }
    meta("", "");
    text("msrc", match mo { Music::Yt(..) => "YouTube", Music::Sc(_) => "SoundCloud", Music::Sp(..) => "Spotify", _ => "Trình phát gốc" });
    nocan(matches!(mo, Music::Sp(..)));
    match mo {
        Music::File(s) => mk_file(s),
        Music::Yt(v, l) => mk_yt(v, l),
        Music::Sc(u) => mk_sc(u),
        Music::Sp(t, id) => mk_sp(t, id),
        Music::Bad => fail("Link nhạc không hợp lệ", "", ""),
    }
}
fn ended() { if with(|s| s.qs.len()) > 1 { step(1); } }
fn step(dir: i32) {
    clear_timeout(with(|s| s.step_t));
    let id = timeout(5000, || with(|s| s.tdir = 1));
    with(|s| { s.tdir = if dir < 0 { -1 } else { 1 }; s.step_t = id; });
    let (n, qi) = with(|s| (s.qs.len() as i32, s.qi as i32));
    let to = ((qi + dir + n) % n) as usize;
    let eng = match with(|s| s.eng.clone()) {
        Some(e) => e,
        None => { if n > 1 { with(|s| s.want = true); load(to); } return; }
    };
    let e2 = eng.clone();
    (eng.pos)(Rc::new(move |i, nn| {
        if nn > 1 && (n == 1 || (if dir > 0 { i < nn - 1 } else { i > 0 })) {
            let f = if dir > 0 { e2.next.clone() } else { e2.prev.clone() };
            if let Some(f) = f { f(); }
            return;
        }
        if n > 1 {
            let src = with(|s| s.qs[to].clone());
            with(|s| s.want = true);
            if let (Some(lu), Music::Sp(t, id)) = (e2.load_uri.clone(), parse_music(&src)) {
                if t == "track" || t == "episode" { with(|s| s.qi = to); lu(t, id); return; }
            }
            load(to);
        } else if e2.nolist {
            panel(true, "Spotify không cho trang web tự chuyển bài trong playlist. Hãy chọn bài ngay trong danh sách này — hoặc dán từng link bài lẻ vào \"music\" để nút chuyển bài hoạt động.", false);
        } else if dir < 0 { (e2.restart)(); }
    }));
}

fn catch_noop(p: Result<js_sys::Promise, JsValue>) {
    if let Ok(p) = p {
        let c = Closure::wrap(Box::new(|_: JsValue| {}) as Box<dyn FnMut(JsValue)>);
        let _ = p.catch(&c);
        c.forget();
    }
}

fn mk_file(src: String) {
    let g = with(|s| s.gen);
    let name = {
        let last = src.split(|c| c == '?' || c == '#').next().unwrap_or("").rsplit('/').next().unwrap_or("");
        let d = js_sys::decode_uri_component(last).ok().map(String::from).unwrap_or_else(|| last.to_string());
        let d = match d.rfind('.') { Some(i) if i > 0 => d[..i].to_string(), _ => d };
        d.replace('_', " ")
    };
    let a = match HtmlAudioElement::new_with_src(&src) { Ok(a) => a, Err(_) => { fail("Link nhạc không hợp lệ", "", ""); return; } };
    a.set_loop(with(|s| s.qs.len()) == 1);
    meta(&name, "");
    with(|s| s.audio = Some(a.clone()));
    let ev = |n: &str, f: Box<dyn Fn()>| { on(a.as_ref(), n, move |_: Event| { if with(|s| s.gen) == g { f(); } }, false); };
    ev("play", Box::new(|| ui(true)));
    ev("pause", Box::new(|| ui(false)));
    let a2 = a.clone();
    ev("timeupdate", Box::new(move || { let d = a2.duration(); prog(if d.is_finite() && d > 0.0 { a2.current_time() / d } else { 0.0 }); }));
    ev("ended", Box::new(ended));
    let (a_play, a_pause, a_rs, a_vol) = (a.clone(), a.clone(), a.clone(), a.clone());
    ready(Eng {
        play: Rc::new(move || catch_noop(a_play.play())), pause: Rc::new(move || { let _ = a_pause.pause(); }),
        next: None, prev: None, restart: Rc::new(move || a_rs.set_current_time(0.0)),
        pos: Rc::new(|cb| cb(0, 1)), vol: Some(Rc::new(move |v| { let _ = a_vol.set_volume(v); })), nolist: false, load_uri: None,
    }, g);
}

fn mk_yt(v: Option<String>, list: Option<String>) {
    let g = with(|s| s.gen);
    let p: Rc<RefCell<JsValue>> = Rc::new(RefCell::new(JsValue::UNDEFINED));
    let errs = Rc::new(Cell::new(0u32));
    let strip = |a: String| -> String { a.strip_suffix(" - Topic").map(String::from).unwrap_or(a) };
    let (p1, list1, v1, errs1) = (p.clone(), list.clone(), v.clone(), errs.clone());
    let go = move || {
        if with(|s| s.gen) != g { return; }
        let info = {
            let p = p1.clone();
            Rc::new(move || { let d = call(&p.borrow(), "getVideoData", &[]); let t = gs(&d, "title"); if !t.is_empty() { meta(&t, &gs(&d, "author").trim_end_matches(" - Topic").to_string()); } })
        };
        let pos: Rc<dyn Fn(PosCb)> = {
            let (p, l) = (p1.clone(), list1.clone());
            Rc::new(move |cb: PosCb| {
                let pl = if l.is_some() { call(&p.borrow(), "getPlaylist", &[]) } else { JsValue::UNDEFINED };
                let n = if js_sys::Array::is_array(&pl) { js_sys::Array::from(&pl).length().max(1) } else { 1 };
                let i = if l.is_some() { call(&p.borrow(), "getPlaylistIndex", &[]).as_f64().unwrap_or(0.0).max(0.0) as u32 } else { 0 };
                cb(i, n);
            })
        };
        let (pr, pe, pi_s, pi_e) = (p1.clone(), p1.clone(), info.clone(), info.clone());
        let (l_r, v_r, e_r, l_s, pos_s) = (list1.clone(), v1.clone(), errs1.clone(), list1.clone(), pos.clone());
        let on_ready = cb0(move || {
            if with(|s| s.gen) != g { return; }
            let p = pr.borrow().clone();
            if l_r.is_some() && with(|s| s.qs.len()) == 1 { call(&p, "setLoop", &[JsValue::TRUE]); }
            (*pi_s)();
            let (a, b, c, d, e, f) = (p.clone(), p.clone(), p.clone(), p.clone(), p.clone(), p.clone());
            ready(Eng {
                play: Rc::new(move || { call(&a, "playVideo", &[]); watch_start(); }), pause: Rc::new(move || { call(&b, "pauseVideo", &[]); }),
                next: Some(Rc::new(move || { call(&c, "nextVideo", &[]); })), prev: Some(Rc::new(move || { call(&d, "previousVideo", &[]); })),
                restart: Rc::new(move || { call(&e, "seekTo", &[0.into(), JsValue::TRUE]); }), pos: pos_s.clone(),
                vol: Some(Rc::new(move |x| { call(&f, "setVolume", &[JsValue::from_f64((x * 100.0).round())]); })), nolist: false, load_uri: None,
            }, g);
        });
        let (l_c, pos_c, p_c) = (list1.clone(), pos.clone(), pe.clone());
        let on_state = cb1(move |e| {
            if with(|s| s.gen) != g { return; }
            let st = gn(&e, "data") as i32;
            if st == 1 || st == 2 || st == 5 { (*pi_e)(); }
            if st == 1 { e_r.set(0); with(|s| s.href.clear()); if let Some(t) = trk() { rm(&t, "lnk"); } ui(true); }
            else if st == 2 || st == 5 { ui(false); }
            else if st == 0 {
                let multi = with(|s| s.qs.len()) > 1;
                if l_c.is_none() { if multi { ended(); } else { call(&p_c.borrow(), "seekTo", &[0.into(), JsValue::TRUE]); call(&p_c.borrow(), "playVideo", &[]); } }
                else if multi { (*pos_c)(Rc::new(|i, n| { if i + 1 >= n { ended(); } })); }
            }
        });
        let (p_e, l_e, v_e) = (p1.clone(), l_s.clone(), v_r.clone());
        let errs2 = errs1.clone();
        let on_error = cb1(move |e| {
            if with(|s| s.gen) != g { return; }
            let c = gn(&e, "data") as i32;
            let why = match c { 101 | 150 => "Chủ video tắt cho phép nhúng".to_string(), 100 => "Video đã bị xoá hoặc ở chế độ riêng tư".to_string(),
                152 | 153 => "Trang chưa gửi referrer cho YouTube (hãy mở qua https)".to_string(), _ => format!("YouTube báo lỗi {}", c) };
            errs2.set(errs2.get() + 1);
            if l_e.is_some() && (c == 101 || c == 150 || c == 100) && errs2.get() < 4 { call(&p_e.borrow(), "nextVideo", &[]); }
            else {
                let href = match &v_e { Some(v) => format!("https://www.youtube.com/watch?v={}", v), None => format!("https://www.youtube.com/playlist?list={}", l_e.clone().unwrap_or_default()) };
                fail(&format!("Không phát được: {}", why), if v_e.is_some() { "Bấm để mở trên YouTube ↗" } else { "" }, &href);
                if with(|s| s.qs.len()) > 1 { timeout(2500, move || { if with(|s| s.gen) == g { step(1); } }); }
            }
        });
        let mut vars = vec![("playsinline", JsValue::from_f64(1.0)), ("controls", JsValue::from_f64(1.0)), ("rel", JsValue::from_f64(0.0))];
        let proto = win().location().protocol().unwrap_or_default();
        if proto.starts_with("http") { vars.push(("origin", JsValue::from_str(&win().location().origin().unwrap_or_default()))); }
        if let Some(l) = &list1 { vars.push(("listType", "playlist".into())); vars.push(("list", JsValue::from_str(l))); }
        let mut opts = vec![("width", JsValue::from_f64(320.0)), ("height", JsValue::from_f64(180.0)), ("playerVars", obj(&vars)),
            ("events", obj(&[("onReady", on_ready), ("onStateChange", on_state), ("onError", on_error)]))];
        if let Some(v) = &v1 { opts.push(("videoId", JsValue::from_str(v))); }
        if let Some(pl) = construct(&["YT", "Player"], &[ghost(), obj(&opts)]) { *p1.borrow_mut() = pl; }
    };
    let go = Rc::new(go);
    let g2 = go.clone();
    set(&js_sys::global().into(), "onYouTubeIframeAPIReady", &cb0(move || (*g2)()));
    if global_has(&["YT", "Player"]) { (*go)(); } else { load_script("https://www.youtube.com/iframe_api", None); }
    if let Some(v) = v {
        spawn_local(async move {
            let url = format!("https://www.youtube.com/oembed?format=json&url={}", String::from(js_sys::encode_uri_component(&format!("https://www.youtube.com/watch?v={}", v))));
            if let Some(j) = crate::presence::fetch_json(&url).await { if with(|s| s.gen) == g { meta(&gs(&j, "title"), &strip(gs(&j, "author_name"))); } }
        });
    }
}

fn mk_sc(url: String) {
    let g = with(|s| s.gen);
    let f = doc().create_element("iframe").unwrap();
    let _ = f.set_attribute("allow", "autoplay");
    let _ = f.set_attribute("height", "166");
    let _ = f.set_attribute("src", &format!("https://w.soundcloud.com/player/?url={}&visual=false&hide_related=true&show_comments=false&show_reposts=false&show_teaser=false", String::from(js_sys::encode_uri_component(&url))));
    if let Some(b) = by_id("mbody") { let _ = b.append_child(&f); }
    let n = Rc::new(Cell::new(0u32));
    let go = move || {
        if with(|s| s.gen) != g { return; }
        let sc = g_path(&["SC", "Widget"]);
        let wf: Function = match sc.dyn_into() { Ok(f) => f, Err(_) => return };
        let w = match wf.call1(&JsValue::NULL, f.as_ref()) { Ok(w) => w, Err(_) => return };
        let events = g_path(&["SC", "Widget", "Events"]);
        let ev = |k: &str| JsValue::from_str(&gs(&events, k));
        let info = { let w = w.clone(); Rc::new(move || {
            let cb = cb1(move |s| {
                if s.is_null() || s.is_undefined() || with(|p| p.gen) != g { return; }
                let artist = { let a = gs(&g_val(&s, "publisher_metadata"), "artist"); if a.is_empty() { gs(&g_val(&s, "user"), "username") } else { a } };
                meta(&gs(&s, "title"), &artist);
                let art = { let a = gs(&s, "artwork_url"); if a.is_empty() { gs(&g_val(&s, "user"), "avatar_url") } else { a } };
                cover(&art.replace("-large.", "-t300x300."));
            });
            call(&w, "getCurrentSound", &[cb]);
        }) };
        let (w1, i1, n1) = (w.clone(), info.clone(), n.clone());
        call(&w, "bind", &[ev("READY"), cb0(move || {
            if with(|s| s.gen) != g { return; }
            (*i1)();
            let n2 = n1.clone();
            call(&w1, "getSounds", &[cb1(move |l| { n2.set(if js_sys::Array::is_array(&l) { js_sys::Array::from(&l).length() } else { 0 }); refresh_nav(); })]);
            let (a, b, c, d, e, h, k) = (w1.clone(), w1.clone(), w1.clone(), w1.clone(), w1.clone(), w1.clone(), w1.clone());
            let n3 = n1.clone();
            ready(Eng {
                play: Rc::new(move || { call(&a, "play", &[]); watch_start(); }), pause: Rc::new(move || { call(&b, "pause", &[]); }),
                next: Some(Rc::new(move || { call(&c, "next", &[]); })), prev: Some(Rc::new(move || { call(&d, "prev", &[]); })),
                restart: Rc::new(move || { call(&e, "seekTo", &[0.into()]); }),
                pos: Rc::new(move |cb: PosCb| { let n = n3.get().max(1); call(&h, "getCurrentSoundIndex", &[cb1(move |i| cb(i.as_f64().unwrap_or(0.0) as u32, n))]); }),
                vol: Some(Rc::new(move |v| { call(&k, "setVolume", &[JsValue::from_f64(v * 100.0)]); })), nolist: false, load_uri: None,
            }, g);
        })]);
        let i2 = info.clone();
        call(&w, "bind", &[ev("PLAY"), cb0(move || { if with(|s| s.gen) == g { ui(true); (*i2)(); } })]);
        call(&w, "bind", &[ev("PAUSE"), cb0(move || { if with(|s| s.gen) == g { ui(false); } })]);
        let (w2, n4) = (w.clone(), n.clone());
        call(&w, "bind", &[ev("FINISH"), cb0(move || {
            let (w3, n5) = (w2.clone(), n4.clone());
            timeout(700, move || {
                if with(|s| s.gen) != g { return; }
                let w4 = w3.clone();
                call(&w3, "isPaused", &[cb1(move |z| {
                    if !z.is_truthy() { return; }
                    if with(|s| s.qs.len()) > 1 {
                        let n6 = n5.get();
                        call(&w4, "getCurrentSoundIndex", &[cb1(move |i| { if n6 < 2 || i.as_f64().unwrap_or(0.0) as u32 >= n6 - 1 { ended(); } })]);
                    } else {
                        if n5.get() > 1 { call(&w4, "skip", &[0.into()]); } else { call(&w4, "seekTo", &[0.into()]); }
                        call(&w4, "play", &[]);
                    }
                })]);
            });
        })]);
    };
    if global_has(&["SC", "Widget"]) { go(); } else { load_script("https://w.soundcloud.com/player/api.js", Some(Box::new(go))); }
}
fn g_path(p: &[&str]) -> JsValue { let mut o: JsValue = js_sys::global().into(); for k in p { o = g(&o, k); } o }
fn g_val(o: &JsValue, k: &str) -> JsValue { g(o, k) }

fn mk_sp(t: String, id: String) {
    let g = with(|s| s.gen);
    let track = Rc::new(Cell::new(t == "track" || t == "episode"));
    let title = Rc::new(move |t: String, id: String| {
        spawn_local(async move {
            let url = format!("https://open.spotify.com/oembed?url={}", String::from(js_sys::encode_uri_component(&format!("https://open.spotify.com/{}/{}", t, id))));
            if let Some(j) = crate::presence::fetch_json(&url).await { if with(|s| s.gen) == g { meta(&gs(&j, "title"), "Spotify"); cover(&gs(&j, "thumbnail_url")); } }
        });
    });
    let (tr2, ti2, t2, id2) = (track.clone(), title.clone(), t.clone(), id.clone());
    let go = Rc::new(move |api: JsValue| {
        if with(|s| s.gen) != g { return; }
        let (tr, ti, t, id) = (tr2.clone(), ti2.clone(), t2.clone(), id2.clone());
        let opts = obj(&[("uri", JsValue::from_str(&format!("spotify:{}:{}", t, id))), ("width", "100%".into()), ("height", JsValue::from_f64(if tr.get() { 80.0 } else { 152.0 }))]);
        let host = ghost();
        let cbk = cb1(move |c| {
            let st = Rc::new(RefCell::new((String::new(), false, false))); // uri, started, fin
            let st1 = st.clone(); let tr_u = tr.clone(); let ti_u = ti.clone();
            call(&c, "addListener", &[JsValue::from_str("playback_update"), cb1(move |e| {
                if with(|s| s.gen) != g { return; }
                let d = g_val(&e, "data");
                let paused = gb(&d, "isPaused");
                ui(!paused);
                let (dur, pos) = (gn(&d, "duration"), gn(&d, "position"));
                if dur > 0.0 { prog(pos / dur); }
                let mut s = st1.borrow_mut();
                if !paused { s.1 = true; s.2 = false; }
                else if tr_u.get() && s.1 && !s.2 && with(|p| p.qs.len()) > 1 && dur > 0.0 && pos >= dur - 800.0 { s.2 = true; drop(s); ended(); return; }
                let uri = gs(&d, "playingURI");
                let parts: Vec<&str> = uri.split(':').collect();
                if parts.len() == 3 && parts[0] == "spotify" && s.0 != uri { s.0 = uri.clone(); drop(s); (*ti_u)(parts[1].to_string(), parts[2].to_string()); }
            })]);
            let (c1, c2, c3, c4, st2, tr3, ti3) = (c.clone(), c.clone(), c.clone(), c.clone(), st.clone(), tr.clone(), ti.clone());
            call(&c, "addListener", &[JsValue::from_str("ready"), cb0(move || {
                let (c1, c2, c3) = (c1.clone(), c2.clone(), c3.clone());
                let (st3, st4) = (st2.clone(), st2.clone());
                let (c5, tr4, ti4) = (c4.clone(), tr3.clone(), ti3.clone());
                ready(Eng {
                    play: Rc::new(move || { if !with(|s| s.playing) { if st3.borrow().1 { call(&c1, "togglePlay", &[]); } else { call(&c1, "play", &[]); } watch_start(); } }),
                    pause: Rc::new(move || { if with(|s| s.playing) { call(&c2, "togglePlay", &[]); } }),
                    next: None, prev: None, restart: Rc::new(move || { call(&c3, "seek", &[0.into()]); }), pos: Rc::new(|cb| cb(0, 1)),
                    vol: None, nolist: !tr3.get(),
                    load_uri: Some(Rc::new(move |t: String, id: String| {
                        { let mut s = st4.borrow_mut(); s.0.clear(); s.1 = false; s.2 = false; }
                        tr4.set(true); prog(0.0);
                        call(&c5, "loadUri", &[JsValue::from_str(&format!("spotify:{}:{}", t, id))]);
                        (*ti4)(t, id);
                        let c6 = c5.clone();
                        timeout(450, move || { if with(|s| s.gen) == g { call(&c6, "play", &[]); } });
                    })),
                }, g);
            })]);
        });
        call(&api, "createController", &[host, opts, cbk]);
    });
    (*title)(t, id);
    let cached = with(|s| s.sp_api.clone());
    match cached {
        Some(api) => (*go)(api),
        None => {
            let g2 = go.clone();
            set(&js_sys::global().into(), "onSpotifyIframeApiReady", &cb1(move |api| { with(|s| s.sp_api = Some(api.clone())); (*g2)(api); }));
            load_script("https://open.spotify.com/embed/iframe-api/v1", None);
        }
    }
}

pub fn init() {
    let qs: Vec<String> = CONFIG.music.iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
    if qs.is_empty() || by_id("player").is_none() { return; }
    let mut vol = CONFIG.music_volume as f64 / 100.0;
    if let Ok(Some(st)) = win().local_storage() { if let Ok(Some(v)) = st.get_item("vol") { if let Ok(f) = v.parse::<f64>() { if (0.0..=1.0).contains(&f) { vol = f; } } } }
    S.with(|s| *s.borrow_mut() = Some(P { qs, qi: 0, gen: 0, playing: false, want: false, muted: false, vol, shown: vol, vanim: 0, auto_opened: false, href: String::new(),
        tdir: 1, eng: None, hint: 0, vt: 0, step_t: 0, hover: 0, sp_api: None, key: String::new(), cover: String::new(), audio: None }));
    if let Some(e) = by_id("vico") { e.set_inner_html(VICO); }
    if let Some(i) = by_id("pimg") { let i2 = i.clone(); on(i.as_ref(), "error", move |_: Event| set_hidden(&i2, true), false); }
    let click = |id: &str, f: Box<dyn Fn()>| { if let Some(e) = by_id(id) { on(e.as_ref(), "click", move |_: Event| f(), false); } };
    click("mclose", Box::new(|| panel(false, "", false)));
    click("play", Box::new(|| {
        match with(|s| s.eng.clone().map(|e| (e, s.playing))) {
            None => { with(|s| s.want = true); watch_start(); }
            Some((e, playing)) => { if playing { (e.pause)(); } else { (e.play)(); } }
        }
    }));
    click("prev", Box::new(|| step(-1)));
    click("next", Box::new(|| step(1)));
    click("mtog", Box::new(|| { let open = by_id("mhost").map(|h| has(&h, "open")).unwrap_or(false); panel(!open, "", false); }));
    if let Some(t) = trk() { on(t.as_ref(), "click", |_: Event| { let h = with(|s| s.href.clone()); if !h.is_empty() { let _ = win().open_with_url_and_target_and_features(&h, "_blank", "noopener"); } }, false); }
    click("vbtn", Box::new(|| {
        let hover = win().match_media("(hover:hover)").ok().flatten().map(|m| m.matches()).unwrap_or(false);
        let slide_open = by_id("vslide").map(|s| has(&s, "open")).unwrap_or(false);
        let nc = by_id("player").map(|p| has(&p, "nocan")).unwrap_or(false);
        if (!hover && !slide_open) || nc { open_vol(); return; }
        with(|s| { s.muted = !s.muted; if !s.muted && s.vol == 0.0 { s.vol = 0.5; } });
        apply_vol(true);
        if let Some(i) = by_id("vico") { pulse(&i, "bump"); }
        if let Some(b) = by_id("vbtn") { pulse(&b, "ring"); }
        open_vol();
    }));
    if let Some(r) = by_id("vrange") {
        on(r.as_ref(), "input", |_: Event| {
            let v = by_id("vrange").and_then(|r| r.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().parse::<f64>().unwrap_or(0.0)).unwrap_or(0.0) / 100.0;
            with(|s| { s.vol = v; s.muted = false; });
            apply_vol(false); open_vol();
            if let Ok(Some(st)) = win().local_storage() { let _ = st.set_item("vol", &v.to_string()); }
        }, false);
    }
    for id in ["vol", "vslide"] {
        if let Some(e) = by_id(id) {
            on(e.as_ref(), "pointerenter", |e: PointerEvent| { if e.pointer_type() == "mouse" { with(|s| s.hover += 1); open_vol(); } }, false);
            on(e.as_ref(), "pointerleave", |e: PointerEvent| {
                if e.pointer_type() != "mouse" { return; }
                with(|s| s.hover = (s.hover - 1).max(0));
                clear_timeout(with(|s| s.vt));
                let id = timeout(450, || { if with(|s| s.hover) == 0 { close_vol(); } });
                with(|s| s.vt = id);
            }, false);
        }
    }
    on(doc().as_ref(), "pointerdown", |e: PointerEvent| {
        let inside = e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| t.closest("#vol,#vslide").ok().flatten().is_some()).unwrap_or(false);
        if !inside { close_vol(); }
    }, false);
    on(win().as_ref(), "resize", |_: Event| {
        if by_id("mhost").map(|h| has(&h, "open")).unwrap_or(false) { place_host(); }
        place_vol();
        for (id, a) in [("mTitle", "data-t"), ("mArtist", "data-t")] { if let Some(e) = by_id(id) { let t = e.get_attribute(a).unwrap_or_default(); mq(id, &t); } }
    }, true);
    if let Some(n) = by_id("next") { set_disabled(&n, CONFIG.music.len() < 2); }
    apply_vol(false);
    load(0);
}

/// Gọi khi người dùng bấm "Come inside" (cử chỉ người dùng → được phép tự phát).
pub fn enter() {
    if S.with(|s| s.borrow().is_none()) { return; }
    with(|s| s.want = true);
    match with(|s| s.eng.clone()) { Some(e) => (e.play)(), None => watch_start() }
}
