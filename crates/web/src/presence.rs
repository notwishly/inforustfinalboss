//! Trạng thái Discord thật qua Lanyard (WebSocket), huy hiệu, banner, thẻ Activity.
//! Parse JSON bằng JSON.parse của trình duyệt (không kéo serde vào WASM → nhỏ hơn ~100 KB).
use crate::dom::*;
use config::{CONFIG, IDLE_HTML};
use js_sys::JSON;
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Element, Event, HtmlElement, HtmlImageElement, MessageEvent, WebSocket};

const DOT_HTML: &str = r#"<span class="dot"><svg viewBox="0 0 24 24" aria-hidden="true"><circle class="s-online" cx="12" cy="12" r="12"/><path class="s-idle" d="M21 14.5A9 9 0 0 1 9.5 3a.6.6 0 0 0-.8-.7A10.5 10.5 0 1 0 21.7 15.3a.6.6 0 0 0-.7-.8z" transform="translate(-.9 -.9) scale(1.08)"/><path class="s-dnd" fill-rule="evenodd" d="M12 0a12 12 0 1 0 0 24 12 12 0 0 0 0-24zM6 10.2h12v3.6H6z"/><path class="s-offline" fill-rule="evenodd" d="M12 0a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 6a6 6 0 1 1 0 12 6 6 0 0 1 0-12z"/></svg></span>"#;
const BI: [&str; 4] = [
    r#"<path d="M6 11h4M8 9v4M15.5 10.5h.01M18 12.5h.01"/><path d="M17.3 6H6.7A3.7 3.7 0 0 0 3 9.8l-.6 5.2A2.5 2.5 0 0 0 6.9 16.6L8.4 15h7.2l1.5 1.6a2.5 2.5 0 0 0 4.5-1.6L21 9.8A3.7 3.7 0 0 0 17.3 6z"/>"#,
    r#"<rect x="3" y="6" width="13" height="12" rx="2.5"/><path d="m16 10.5 5-3v9l-5-3z"/>"#,
    r#"<path d="M9 18V6l11-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/>"#,
    r#"<circle cx="12" cy="12" r="9"/><path d="m10 8.5 5.5 3.5-5.5 3.5z"/>"#,
];

thread_local! {
    static LAST: RefCell<Option<JsValue>> = RefCell::new(None);
    static LAST_AV: RefCell<String> = RefCell::new(String::new());
    static LAST_HTML: RefCell<String> = RefCell::new(String::new());
    static FETCHED: RefCell<String> = RefCell::new(String::new());
    static CUSTOM: RefCell<String> = RefCell::new(String::new());
    static ICONS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static HAS_BAR: Cell<bool> = Cell::new(false);
}

fn badge(ty: usize) -> String {
    format!(r#"<span class="rn-small fb" aria-hidden="true"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">{}</svg></span>"#, BI.get(ty).unwrap_or(&BI[0]))
}
fn mmss(ms: f64) -> String {
    let t = (ms / 1000.0).floor().max(0.0) as u64;
    let (h, m, s) = (t / 3600, t % 3600 / 60, t % 60);
    if h > 0 { format!("{}:{:02}:{:02}", h, m, s) } else { format!("{}:{:02}", m, s) }
}
fn elapsed(t: f64) -> String {
    let m = ((js_sys::Date::now() - t) / 60000.0).floor().max(0.0) as u64;
    if m < 60 { format!("{} minutes", m) } else { format!("{} hours {} minutes", m / 60, m % 60) }
}
fn progress(st: f64, en: f64) -> String {
    format!(r#"<div class="sp-w"><div class="sp"><i data-s="{}" data-e="{}"></i></div><div class="sp-t"><span class="c">0:00</span><span>{}</span></div></div>"#, st as i64, en as i64, mmss(en - st))
}
fn asset_url(l: &str, app: &str, size: u32) -> String {
    if let Some(r) = l.strip_prefix("mp:external/") { return format!("https://media.discordapp.net/external/{}", r); }
    if !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()) && !app.is_empty() {
        return format!("https://cdn.discordapp.com/app-assets/{}/{}.png?size={}", app, l, size);
    }
    String::new()
}

fn act_card(mut tag: String, x: &JsValue, verb: &str) -> String {
    let ts = g(x, "timestamps");
    let (st, en) = (gn(&ts, "start"), gn(&ts, "end"));
    let has_bar = st > 0.0 && en > 0.0;
    let ty = gn(x, "type") as usize;
    let music = ty == 2;
    let assets = g(x, "assets");
    let (title, rows): (String, Vec<String>) = if music {
        (if gs(x, "details").is_empty() { gs(x, "name") } else { gs(x, "details") }, vec![gs(x, "state"), gs(&assets, "large_text")])
    } else { (gs(x, "name"), vec![gs(x, "details"), gs(x, "state")]) };
    let mut rows: String = rows.iter().filter(|r| !r.is_empty()).map(|r| format!("<p>{}</p>", esc(r))).collect();
    if !has_bar && st > 0.0 { rows.push_str(&format!(r#"<p class="tm">Đã {} {}</p>"#, verb, elapsed(st))); }
    if music && !gs(x, "state").is_empty() { tag = format!("Cùng lắng nghe {}", esc(&gs(x, "state"))); }
    let app = gs(x, "application_id");
    let large = if gs(&assets, "large_image").is_empty() { gs(&assets, "small_image") } else { gs(&assets, "large_image") };
    let img = asset_url(&large, &app, 128);
    let small = asset_url(&gs(&assets, "small_image"), &app, 64);
    let art = if !img.is_empty() { format!(r#"<img class="rn-art" alt="" data-ty="{}" src="{}">"#, ty, esc(&img)) }
        else { format!(r#"<div class="rn-art ph"{}>{}</div>"#, if app.is_empty() { String::new() } else { format!(r#" data-app="{}""#, esc(&app)) }, if music { "🎵" } else { "🎮" }) };
    let sm = if !small.is_empty() { format!(r#"<img class="rn-small" alt="" data-ty="{}" src="{}">"#, ty, esc(&small)) } else { badge(ty) };
    format!(r#"<div class="rn-tag">{tag}</div><div class="rn-row"><div class="rn-img">{art}{sm}</div><div><b>{}</b>{rows}</div></div>{}"#,
        esc(&title), if has_bar { progress(st, en) } else { String::new() })
}

fn fix_imgs(rn: &Element) {
    if let Ok(l) = rn.query_selector_all("img.rn-small, img.rn-art") {
        for i in 0..l.length() {
            let im: HtmlImageElement = match l.item(i).and_then(|n| n.dyn_into().ok()) { Some(i) => i, None => continue };
            let small = im.class_list().contains("rn-small");
            let ty = im.get_attribute("data-ty").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
            let el: Element = im.clone().unchecked_into();
            let bad = move || {
                if small { el.set_outer_html(&badge(ty)); }
                else if el.parent_element().is_some() {
                    el.set_outer_html(&format!(r#"<div class="rn-art ph">{}</div>"#, if ty == 2 { "🎵" } else { "🎮" }));
                }
            };
            let bad = Rc::new(bad);
            if im.complete() && im.natural_width() == 0 { (*bad)(); continue; }
            let b2 = bad.clone();
            on(im.as_ref(), "error", move |_: Event| (*b2)(), false);
        }
    }
}

pub async fn fetch_json(url: &str) -> Option<JsValue> {
    let r = JsFuture::from(win().fetch_with_str(url)).await.ok()?;
    let r: web_sys::Response = r.dyn_into().ok()?;
    JsFuture::from(r.json().ok()?).await.ok()
}
pub fn enc(s: &str) -> String { String::from(js_sys::encode_uri_component(s)) }

fn fill_icons(rn: &Element) {
    for el in rn.query_selector_all(".ph[data-app]").map(|l| (0..l.length()).filter_map(|i| l.item(i)).collect::<Vec<_>>()).unwrap_or_default() {
        let el: Element = match el.dyn_into() { Ok(e) => e, Err(_) => continue };
        let id = el.get_attribute("data-app").unwrap_or_default();
        let cached = ICONS.with(|c| c.borrow().get(&id).cloned());
        match cached {
            Some(u) if !u.is_empty() => put_icon(&id, &u),
            Some(_) => {}
            None => {
                ICONS.with(|c| c.borrow_mut().insert(id.clone(), String::new()));
                spawn_local(async move {
                    if let Some(j) = fetch_json(&format!("https://discord.com/api/v10/applications/{}/rpc", enc(&id))).await {
                        let ic = gs(&j, "icon");
                        if !ic.is_empty() {
                            let url = format!("https://cdn.discordapp.com/app-icons/{}/{}.png?size=128", id, ic);
                            ICONS.with(|c| c.borrow_mut().insert(id.clone(), url.clone()));
                            put_icon(&id, &url);
                        }
                    }
                });
            }
        }
    }
}
fn put_icon(id: &str, url: &str) {
    for cur in qa(&format!(r#"#rn .ph[data-app="{}"]"#, id)) {
        cur.set_outer_html(&format!(r#"<img class="rn-art" alt="" src="{}">"#, esc(url)));
    }
}

fn act_mq() {
    if crate::perf::reduced() { return; }
    for el in qa("#rn .rn-row b, #rn .rn-row p") {
        let t = match el.get_attribute("data-t") { Some(t) => t, None => { let t = el.text_content().unwrap_or_default(); let _ = el.set_attribute("data-t", &t); t } };
        rm(&el, "mq");
        let _ = el.unchecked_ref::<HtmlElement>().style().remove_property("--mqd");
        el.set_text_content(Some(&t));
        if el.client_width() == 0 || el.scroll_width() <= el.client_width() + 1 { continue; }
        let h = esc(&t);
        el.set_inner_html(&format!(r#"<span class="mq-in"><span>{h}</span><span aria-hidden="true">{h}</span></span>"#));
        add(&el, "mq");
        let w = el.query_selector(".mq-in > span").ok().flatten().and_then(|s| s.dyn_into::<HtmlElement>().ok()).map(|s| s.offset_width() as f64).unwrap_or(0.0);
        style(&el, "--mqd", &format!("{:.1}s", (w / 36.0).max(6.0)));
    }
}

fn render(d: &JsValue) {
    LAST.with(|l| *l.borrow_mut() = Some(d.clone()));
    let st_raw = gs(d, "discord_status");
    let (st, color, label) = match st_raw.as_str() {
        "online" => ("online", "#3ddc84", "Online on Discord"),
        "idle" => ("idle", "#ffb830", "Idle on Discord"),
        "dnd" => ("dnd", "#ff5d6c", "Do not disturb"),
        _ => ("offline", "#747487", "Offline"),
    };
    style(&root(), "--st", color);
    let _ = root().set_attribute("data-st", st);
    if let Some(e) = by_id("stText") { e.set_text_content(Some(label)); let _ = e.set_attribute("data-st", st); }
    let u = g(d, "discord_user");
    if !u.is_undefined() && !u.is_null() {
        let av = gs(&u, "avatar");
        if !av.is_empty() {
            let dec = gs(&g(&u, "avatar_decoration_data"), "asset");
            let key = format!("{}|{}|{}", gs(&u, "id"), av, dec);
            if LAST_AV.with(|l| *l.borrow() != key) {
                LAST_AV.with(|l| *l.borrow_mut() = key);
                let html = format!(r#"<img alt="" src="https://cdn.discordapp.com/avatars/{}/{}{}?size=256">{}{}"#, esc(&gs(&u, "id")), esc(&av), if av.starts_with("a_") { ".gif" } else { ".png" },
                    if dec.is_empty() { String::new() } else { format!(r#"<img class="deco" alt="" src="https://cdn.discordapp.com/avatar-decoration-presets/{}.png?size=256&passthrough=true">"#, esc(&dec)) }, DOT_HTML);
                if let Some(a) = by_id("avatar") { a.set_inner_html(&html); }
            }
        }
        let un = gs(&u, "username");
        if !un.is_empty() { text("handle", &if CONFIG.pronouns.is_empty() { un } else { format!("{} \u{2022} {}", un, CONFIG.pronouns) }); }
        let guild = { let p = g(&u, "primary_guild"); if p.is_undefined() || p.is_null() { g(&u, "clan") } else { p } };
        if let Some(gt) = by_id("gtag") {
            if !gs(&guild, "tag").is_empty() && g(&guild, "identity_enabled") != JsValue::FALSE {
                let (bd, gid) = (gs(&guild, "badge"), gs(&guild, "identity_guild_id"));
                let img = if !bd.is_empty() && !gid.is_empty() { format!(r#"<img alt="" src="https://cdn.discordapp.com/clan-badges/{}/{}.png?size=32">"#, esc(&gid), esc(&bd)) } else { String::new() };
                gt.set_inner_html(&format!("{}{}", img, esc(&gs(&guild, "tag"))));
                set_hidden(&gt, false);
            } else { set_hidden(&gt, true); }
        }
        if CONFIG.sync_discord {
            let mut nm = gs(&u, "global_name");
            if nm.is_empty() { nm = gs(&u, "display_name"); }
            if nm.is_empty() { nm = gs(&u, "username"); }
            if !nm.is_empty() { text("pname", &nm); }
        }
    }
    let acts = ga(d, "activities");
    if CONFIG.sync_discord {
        let custom = acts.iter().find(|x| gn(x, "type") == 4.0);
        let txt = custom.map(|c| {
            let em = g(c, "emoji");
            let e = if !gs(&em, "name").is_empty() && g(&em, "id").is_undefined() { format!("{} ", gs(&em, "name")) } else { String::new() };
            format!("{}{}", e, gs(c, "state")).trim().to_string()
        }).unwrap_or_default();
        if let Some(b) = by_id("bubble") { b.set_text_content(Some(&txt)); set_hidden(&b, txt.is_empty()); }
    }
    let spotify = gb(d, "listening_to_spotify") && !g(d, "spotify").is_undefined();
    let mut cards: Vec<String> = Vec::new();
    if spotify {
        let sp = g(d, "spotify");
        let ts = g(&sp, "timestamps");
        let (s0, e0) = (gn(&ts, "start"), gn(&ts, "end"));
        cards.push(format!(r#"<div class="rn-item"><div class="rn-tag">Đang nghe Spotify</div><div class="rn-row"><img class="rn-art" alt="" src="{}"><div><b>{}</b><p>{}</p></div></div>{}</div>"#,
            esc(&gs(&sp, "album_art_url")), esc(&gs(&sp, "song")), esc(&gs(&sp, "artist")), if s0 > 0.0 && e0 > 0.0 { progress(s0, e0) } else { String::new() }));
    }
    for x in &acts {
        let ty = gn(x, "type") as i32;
        if ty == 4 || (ty == 2 && gs(x, "name") == "Spotify" && spotify) { continue; }
        let (t, v) = match ty { 0 => ("Đang chơi", "chơi"), 1 => ("Đang stream", "xem"), 2 => ("Đang nghe", "nghe"), 3 => ("Đang xem", "xem"), _ => ("Hoạt động", "chơi") };
        cards.push(format!(r#"<div class="rn-item">{}</div>"#, act_card(t.to_string(), x, v)));
    }
    let html = if cards.is_empty() { IDLE_HTML.to_string() } else { cards.concat() };
    if LAST_HTML.with(|l| *l.borrow() != html) {
        LAST_HTML.with(|l| *l.borrow_mut() = html.clone());
        if let Some(rn) = by_id("rn") {
            rn.set_inner_html(&html);
            HAS_BAR.with(|b| b.set(html.contains("data-s=")));
            fix_imgs(&rn);
            fill_icons(&rn);
            raf_once(act_mq);
        }
    }
    tick_sp();
}

fn tick_sp() {
    if !HAS_BAR.with(|b| b.get()) { return; }
    let now = js_sys::Date::now();
    for bar in qa(".sp i[data-s]") {
        let n = |k: &str| bar.get_attribute(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        let (st, en) = (n("data-s"), n("data-e"));
        if st <= 0.0 || en <= st { continue; }
        let t = now.max(st).min(en);
        style(&bar, "width", &format!("{:.2}%", (t - st) / (en - st) * 100.0));
        if let Some(c) = bar.parent_element().and_then(|p| p.parent_element()).and_then(|p| p.query_selector(".c").ok().flatten()) { c.set_text_content(Some(&mmss(t - st))); }
    }
}

fn connect() {
    let ws = match WebSocket::new("wss://api.lanyard.rest/socket") { Ok(w) => w, Err(_) => return };
    let hb = Rc::new(Cell::new(0));
    let (ws2, hb2) = (ws.clone(), hb.clone());
    let onmsg = Closure::wrap(Box::new(move |e: MessageEvent| {
        let data = match e.data().as_string() { Some(s) => s, None => return };
        let m = match JSON::parse(&data) { Ok(m) => m, Err(_) => return };
        let op = gn(&m, "op") as i32;
        if op == 1 {
            let _ = ws2.send_with_str(&format!(r#"{{"op":2,"d":{{"subscribe_to_id":"{}"}}}}"#, CONFIG.discord_id));
            let ms = (gn(&g(&m, "d"), "heartbeat_interval") as i32).max(1000);
            let ws3 = ws2.clone();
            hb2.set(interval(ms, move || { let _ = ws3.send_with_str(r#"{"op":3}"#); }));
        } else if op == 0 {
            let t = gs(&m, "t");
            if t == "INIT_STATE" || t == "PRESENCE_UPDATE" { render(&g(&m, "d")); }
        }
    }) as Box<dyn FnMut(MessageEvent)>);
    ws.set_onmessage(Some(onmsg.as_ref().unchecked_ref()));
    onmsg.forget();
    let onclose = Closure::wrap(Box::new(move |_: Event| { clear_interval(hb.get()); timeout(5000, connect); }) as Box<dyn FnMut(Event)>);
    ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
    onclose.forget();
    let ws4 = ws.clone();
    let onerr = Closure::wrap(Box::new(move |_: Event| { let _ = ws4.close(); }) as Box<dyn FnMut(Event)>);
    ws.set_onerror(Some(onerr.as_ref().unchecked_ref()));
    onerr.forget();
}

fn render_badges() {
    if let Some(b) = by_id("badges") {
        let html = FETCHED.with(|f| f.borrow().clone()) + &CUSTOM.with(|c| c.borrow().clone());
        b.set_inner_html(&html);
    }
}

fn load_badges(id: String) {
    spawn_local(async move {
        if let Some(j) = fetch_json(&format!("https://dcdn.dstn.to/profile/{}", enc(&id))).await {
            let mut list = ga(&j, "badges");
            if list.is_empty() { list = ga(&g(&j, "user_profile"), "badges"); }
            if list.is_empty() { list = ga(&g(&j, "profile"), "badges"); }
            let html: String = list.iter().filter(|b| !gs(b, "icon").is_empty()).map(|b| {
                let t = { let d = gs(b, "description"); if d.is_empty() { gs(b, "id") } else { d } };
                format!(r#"<span class="bdg"{}><img alt="" src="https://cdn.discordapp.com/badge-icons/{}.png"></span>"#,
                    if t.is_empty() { String::new() } else { format!(r#" title="{}""#, esc(&t)) }, esc(&gs(b, "icon")))
            }).collect();
            FETCHED.with(|f| *f.borrow_mut() = html);
            render_badges();
        }
    });
}

pub fn init() {
    if let Some(b) = by_id("badges") { CUSTOM.with(|c| *c.borrow_mut() = b.inner_html()); }
    if CONFIG.discord_id.is_empty() { return; }
    crate::banner::init();
    load_badges(CONFIG.discord_id.to_string());
    connect();
    interval(1000, tick_sp);
    interval(30000, || { if let Some(d) = LAST.with(|l| l.borrow().clone()) { render(&d); } });
    let t = Rc::new(Cell::new(0));
    on(win().as_ref(), "resize", move |_: Event| { clear_timeout(t.get()); t.set(timeout(150, act_mq)); }, true);
}
