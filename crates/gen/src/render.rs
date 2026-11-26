use crate::icons::ICONS;
use config::*;

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"), '\'' => o.push_str("&#39;"), _ => o.push(ch),
        }
    }
    o
}

/// Percent-encode mọi thứ trừ [A-Za-z0-9-_.~] → dùng an toàn trong url() không dấu nháy, trong thuộc tính style.
fn uri_enc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { o.push(b as char); } else { o.push_str(&format!("%{:02X}", b)); }
    }
    o
}

fn rgb(h: &str) -> String {
    let h = h.trim_start_matches('#');
    let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    let n = u32::from_str_radix(&h, 16).unwrap_or(0);
    format!("{},{},{}", n >> 16 & 255, n >> 8 & 255, n & 255)
}

/// Sprite bông tuyết; `blur` > 0 → làm mờ "nướng" sẵn (raster một lần, không dùng filter CSS trên phần tử đang animate).
fn flake(color: &str, blur: f32) -> String {
    let arm = r#"<path d="M0 0V-40M0 -24.8L-11.1 -31.2M0 -24.8L11.1 -31.2"/>"#;
    let mut g = String::new();
    for a in (0..360).step_by(60) { g.push_str(&format!(r#"<g transform="rotate({a})">{arm}</g>"#)); }
    let (vb, defs, f) = if blur > 0.0 {
        ("-58 -58 116 116", format!(r##"<defs><filter id="b" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="{blur}"/></filter></defs>"##), r##" filter="url(#b)""##)
    } else { ("-46 -46 92 92", String::new(), "") };
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="92" height="92" viewBox="{vb}">{defs}<g{f} fill="none" stroke="{color}" stroke-width="5.8" stroke-linecap="round" stroke-linejoin="round">{g}</g></svg>"#)
}
fn data_svg(svg: &str) -> String { format!("data:image/svg+xml,{}", uri_enc(svg)) }

fn find<'a>(m: &'a [(&str, &str)], k: &str) -> Option<&'a str> { m.iter().find(|(n, _)| *n == k).map(|(_, v)| *v) }

fn is_ico(c: &Config, n: &str) -> bool {
    let k = n.to_lowercase();
    ICONS.iter().any(|i| i.0 == k) || find(c.icons, n).is_some() || find(c.icons, &k).is_some() || n.contains('/') || n.contains('.')
}

fn ico(c: &Config, name: &str, color: &str) -> String {
    if name.is_empty() { return String::new(); }
    let k = name.to_lowercase();
    let v = find(c.icons, name).or_else(|| find(c.icons, &k));
    let b = ICONS.iter().find(|i| i.0 == k);
    let mut col = color;
    if col.is_empty() { col = find(c.icon_colors, &k).unwrap_or(""); }
    if col.is_empty() && v.is_none() { if let Some(b) = b { col = b.2; } }
    let st = if col.is_empty() { String::new() } else { format!(r#" style="color:{}""#, esc(col)) };
    let svg = match (v, b) {
        (Some(v), _) => {
            let t = v.trim_start();
            if t.starts_with("<svg") { v.to_string() }
            else if t.starts_with(['M', 'm']) { format!(r#"<svg viewBox="0 0 24 24"><path d="{}"/></svg>"#, esc(v)) }
            else { String::new() }
        }
        (None, Some(b)) => format!(r#"<svg viewBox="0 0 24 24" aria-hidden="true">{}</svg>"#, b.1),
        _ => String::new(),
    };
    if !svg.is_empty() { format!(r#"<span class="ico"{st}>{svg}</span>"#) }
    else { format!(r#"<img class="ico" alt="" src="{}">"#, esc(v.unwrap_or(name))) }
}

fn link(href: &str, cls: &str, inner: &str) -> String {
    format!(r#"<a class="{cls}" href="{}" target="_blank" rel="noopener">{inner}</a>"#, esc(href))
}

/// Số ngẫu nhiên xác định (LCG) → HTML build ổn định, bông tuyết không đổi giữa các lần build.
struct Rng(u32);
impl Rng { fn f(&mut self) -> f32 { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); (self.0 >> 8) as f32 / 16777216.0 } }

fn flakes() -> String {
    let mut r = Rng(0x5eed_2026);
    let mut o = String::new();
    for i in 0..34 {
        let big = i % 7 == 0;
        let sz = if big { 30.0 + r.f() * 16.0 } else { 12.0 + r.f() * 12.0 };
        let cls = if big { " big" } else if i % 3 == 0 { " far" } else { "" };
        o.push_str(&format!(
            r#"<i class="flake{cls}" style="left:{:.1}%;--s:{:.1}px;--d:{:.1}s;--dl:-{:.1}s;--x:{:.0}px"></i>"#,
            r.f() * 100.0, sz, 9.0 + r.f() * 9.0, r.f() * 16.0, r.f() * 160.0 - 60.0));
    }
    o
}

fn fill(tpl: &str, vars: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(tpl.len() + 8192);
    let mut rest = tpl;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        match after.find("}}") {
            Some(j) => {
                let key = &after[..j];
                match vars.iter().find(|(k, _)| *k == key) {
                    Some((_, v)) => out.push_str(v),
                    None => { out.push_str("{{"); out.push_str(key); out.push_str("}}"); }
                }
                rest = &after[j + 2..];
            }
            None => { out.push_str(&rest[i..]); rest = ""; }
        }
    }
    out.push_str(rest);
    out
}

fn font_link(q: &str) -> String {
    let u = format!("https://fonts.googleapis.com/css2?family={q}&display=swap");
    format!(r#"<link href="{u}" rel="stylesheet" media="print" onload="this.media='all'"><noscript><link href="{u}" rel="stylesheet"></noscript>"#)
}

pub fn page(c: &Config, has_bg: bool) -> String {
    let t = &c.theme;
    let dc_url = format!("https://discord.com/users/{}", c.discord_id);

    let links: String = c.links.iter().map(|l| {
        let href = if l.href.is_empty() { dc_url.as_str() } else { l.href };
        link(href, "pill", &format!("{}<span>{}</span>", ico(c, l.icon, l.color), esc(l.label)))
    }).collect();
    let team: String = c.team.iter().map(|l| if l.href.is_empty() {
        format!(r#"<div class="trow off"><span>{}<s>{}</s></span></div>"#, ico(c, l.icon, l.color), esc(l.label))
    } else {
        link(l.href, "trow", &format!("<span>{}{}</span><i>↗</i>", ico(c, l.icon, l.color), esc(l.label)))
    }).collect();
    let boxes: String = c.hobbies.iter().map(|h| {
        let ic = if is_ico(c, h.icon) { ico(c, h.icon, h.color) } else { esc(h.icon) };
        format!(r#"<div class="hb-box"><span class="hb-ic">{ic}</span><div><b>{}</b><small>{}</small></div></div>"#, esc(h.title), esc(h.desc))
    }).collect();
    let hobby = format!(r#"<div class="card tile hobby rv" style="--i:3"><div class="hb"><b class="hb-title">{}</b><div class="hb-grid">{boxes}</div></div></div>"#, esc(c.hobby_title));
    let skills: String = c.skills.iter().map(|s| format!(
        r#"<div><div class="n">{p}%</div><div class="l">{}</div><div class="bar" style="width:{p}%"></div></div>"#, esc(s.label), p = s.pct)).collect();
    let badges: String = c.badges.iter().map(|b| format!(r#"<span class="bdg" data-c title="{}">{}</span>"#, esc(b.title), b.html)).collect();

    let mut theme = format!(
        "--accent:{acc};--ac:{ac};--gl:{gl};--solid:{so};--bg:{ba};--sh:{sh};--sh1:{s1};--sh2:{s2};--b1:{b1};--b2:{b2};--b3:{b3};--b4:{b4};--tint:rgba(255,255,255,{gs});--blur:blur({bl}px) saturate(1.8) brightness(1.1);--isz:{isz}em;",
        acc = t.accent, ac = rgb(t.accent), gl = rgb(t.glow), so = t.solid, ba = t.base, sh = rgb(t.shade), s1 = t.shade_top, s2 = t.shade_bottom,
        b1 = t.blobs[0], b2 = t.blobs[1], b3 = t.blobs[2], b4 = t.blobs[3], gs = t.glass, bl = t.blur, isz = c.icon_size);
    theme.push_str(&format!("--flake:url({});--flake-far:url({});--flake-big:url({})",
        data_svg(&flake("#fff", 0.0)), data_svg(&flake("#fff", 7.5)), data_svg(&flake("#fff", 6.0))));

    let bg_url = c.bg.replace('\'', "%27");
    let banner_style = format!("height:{}px;object-position:{}", c.banner_height, esc(c.banner_position));
    let (banner_img, svg_hide) = if c.banner.is_empty() {
        (format!(r#"<img class="banner" id="bannerImg" alt="" hidden style="{banner_style}">"#), "")
    } else {
        (format!(r#"<img class="banner" id="bannerImg" alt="" src="{}" style="{banner_style}">"#, esc(c.banner)), ";display:none")
    };

    let mut body_class = String::new();
    if has_bg { body_class.push_str(" has-bg"); }
    match c.name_style { NameStyle::Round => body_class.push_str(" name-round"), NameStyle::Modern => body_class.push_str(" name-modern"), NameStyle::Gothic => {} }
    let body_class = if body_class.is_empty() { String::new() } else { format!(r#" class="{}""#, body_class.trim()) };

    let mut fonts = font_link("Be+Vietnam+Pro:wght@400;500;600;700;800&family=Fraunces:opsz,wght@9..144,300;9..144,600;9..144,800");
    match c.name_style { NameStyle::Gothic => fonts.push_str(&font_link("Pirata+One")), NameStyle::Round => fonts.push_str(&font_link("Baloo+2:wght@800")), NameStyle::Modern => {} }

    let music = !c.music.is_empty();
    let vars: Vec<(&str, String)> = vec![
        ("THEME_VARS", theme), ("TITLE", esc(c.intro_name)), ("DESC", esc(c.description)), ("BASE", esc(t.base)),
        ("FAVICON", esc(&data_svg(&flake(t.accent, 0.0)))),
        ("PRELOAD", if has_bg && !c.bg.starts_with("http") { format!(r#"<link rel="preload" as="image" href="{}" fetchpriority="high">"#, esc(c.bg)) } else { String::new() }),
        ("FONT_LINKS", fonts), ("CSS", include_str!("../style.css").to_string()), ("BODY_CLASS", body_class),
        ("BG_STYLE", if has_bg { format!(r#" style="background-image:url('{}')""#, esc(&bg_url)) } else { String::new() }),
        ("FLAKES", if c.snow { flakes() } else { String::new() }),
        ("INTRO_NAME", esc(c.intro_name)),
        ("BANNER_H", c.banner_height.to_string()), ("BANNER_SVG_HIDE", svg_hide.to_string()), ("BANNER_IMG", banner_img),
        ("BC0", esc(c.banner_colors[0])), ("BC1", esc(c.banner_colors[1])), ("BC2", esc(c.banner_colors[2])),
        ("N1", esc(c.name_gradient[0])), ("N2", esc(c.name_gradient[1])),
        ("NAME", esc(c.name)), ("HANDLE", esc(c.handle)), ("LOCATION", esc(c.location)), ("QUOTE", esc(c.quote)),
        ("LINKS", links), ("IDLE", IDLE_HTML.to_string()), ("TEAM_TITLE", esc(c.team_title)), ("TEAM", team),
        ("HOBBY", hobby), ("SKILLS", skills),
        ("PLAYER", if music { include_str!("../player.html").to_string() } else { String::new() }),
        ("MUSIC", if music { include_str!("../music.html").to_string() } else { String::new() }),
    ];
    let mut html = fill(include_str!("../template.html"), &vars);
    // huy hiệu tuỳ chỉnh (huy hiệu Discord do WASM chèn thêm phía trước)
    html = html.replacen(r#"<div class="badges" id="badges"></div>"#, &format!(r#"<div class="badges" id="badges">{badges}</div>"#), 1);
    html
}
