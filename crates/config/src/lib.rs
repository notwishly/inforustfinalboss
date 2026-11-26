//! CẤU HÌNH — chỉ cần sửa file này (tương đương `var C` của bản HTML cũ).
//! Dùng chung cho trình sinh trang (gen) và WASM (web) nên không có chuỗi nào bị lệch.

pub struct Link {
    pub label: &'static str,
    pub href: &'static str, // "" = (links) trang Discord / (team) gạch bỏ
    pub icon: &'static str,
    pub color: &'static str, // "" = mặc định
}
pub struct Hobby { pub icon: &'static str, pub title: &'static str, pub desc: &'static str, pub color: &'static str }
pub struct Skill { pub label: &'static str, pub pct: u8 }
pub struct Badge { pub title: &'static str, pub html: &'static str }
pub struct Theme {
    pub accent: &'static str, pub glow: &'static str, pub solid: &'static str, pub base: &'static str,
    pub shade: &'static str, pub shade_top: f32, pub shade_bottom: f32,
    pub blobs: [&'static str; 4], pub glass: f32, pub blur: u32,
}
#[derive(PartialEq, Clone, Copy)]
pub enum NameStyle { Gothic, Modern, Round }

pub struct Config {
    pub discord_id: &'static str, // "" = tắt trạng thái thật
    pub sync_discord: bool,       // lấy tên / bubble / avatar từ Discord
    pub intro_name: &'static str,
    pub name: &'static str,
    pub handle: &'static str,
    pub pronouns: &'static str,
    pub location: &'static str,
    pub quote: &'static str,
    pub description: &'static str, // <meta description>
    pub name_style: NameStyle,
    pub name_gradient: [&'static str; 2],
    pub bg: &'static str, // đường dẫn trong public/ (hoặc URL http); "" = nền gradient
    pub banner: &'static str,
    pub banner_sync: bool,
    pub banner_proxy: &'static str, // URL Cloudflare Worker (?id=…) trả {"url":…}; "" = dùng dịch vụ công cộng
    pub banner_refresh: u32,        // giây: tự kiểm tra lại banner Discord (0 = tắt)
    pub banner_height: u32,
    pub banner_position: &'static str,
    pub banner_colors: [&'static str; 3],
    pub theme: Theme,
    pub favicon_spin: bool,
    pub snow: bool,
    pub snow_speed: f32,
    pub music: &'static [&'static str], // link/file nhạc; rỗng = ẩn trình phát
    pub music_volume: u8,
    pub music_title: &'static str,
    pub music_artist: &'static str,
    pub badges: &'static [Badge],
    pub icon_size: f32,
    pub icon_colors: &'static [(&'static str, &'static str)],
    pub icons: &'static [(&'static str, &'static str)], // icon thêm/ghi đè: path SVG | URL ảnh | mã <svg>
    pub links: &'static [Link],
    pub team_title: &'static str,
    pub team: &'static [Link],
    pub hobby_title: &'static str,
    pub hobbies: &'static [Hobby],
    pub skills: &'static [Skill],
}

pub const CONFIG: Config = Config {
    discord_id: "726040172600361011",
    sync_discord: true,
    intro_name: "wishly",
    name: "user",
    handle: "user",
    pronouns: "coldest person",
    location: "📍 Việt Nam",
    quote: "“While they're out partying btw, ahh almost almost”",
    description: "wishly — it's snowing outside. come in.",
    name_style: NameStyle::Gothic,
    name_gradient: ["#c4dbff", "#5c9aff"],
    bg: "img/bg.jpg",
    banner: "",
    banner_sync: true,
    banner_proxy: "",
    banner_refresh: 0,
    banner_height: 184,
    banner_position: "center",
    banner_colors: ["#12294a", "#4d7fb3", "#dcecff"],
    theme: Theme {
        accent: "#bfe0ff", glow: "#8fc4f2", solid: "#14284a", base: "#081120", shade: "#081120",
        shade_top: 0.35, shade_bottom: 0.7,
        blobs: ["#2f74d8", "#8b5cf6", "#ec6fb4", "#1fb5cc"], glass: 0.07, blur: 9,
    },
    favicon_spin: true,
    snow: true,
    snow_speed: 1.0,
    music: &["https://soundcloud.com/sandy-personal/sets/outsider-house-mix-2026-night?si=9ef20fe84d174e7ba4b2efb3577aa188&utm_source=clipboard&utm_medium=text&utm_campaign=social_sharing"],
    music_volume: 40,
    music_title: "",
    music_artist: "",
    badges: &[],
    icon_size: 1.2,
    icon_colors: &[],
    icons: &[],
    links: &[
        Link { label: "Discord", href: "https://discord.com/users/726040172600361011", icon: "discord", color: "" },
        Link { label: "GitHub", href: "https://github.com/notwishly", icon: "github", color: "" },
        Link { label: "Steam", href: "https://steamcommunity.com/id/wishly_/", icon: "steam", color: "" },
        Link { label: "Facebook", href: "https://www.facebook.com/imwishlyy", icon: "facebook", color: "" },
    ],
    team_title: "indev",
    team: &[
        Link { label: "facebook", href: "", icon: "facebook", color: "" },
        Link { label: "tiktok", href: "", icon: "tiktok", color: "" },
        Link { label: "discord", href: "", icon: "discord", color: "" },
    ],
    hobby_title: "Hobby",
    hobbies: &[
        Hobby { icon: "🎮", title: "Gaming", desc: "FPS, Open World, Racing, ...", color: "" },
        Hobby { icon: "🎧", title: "Music", desc: "...", color: "" },
        Hobby { icon: "🎬", title: "Movie", desc: "Romance anime", color: "" },
    ],
    skills: &[Skill { label: "Steal code and Vibe code", pct: 100 }],
};

/// HTML của thẻ "Activity" khi không có hoạt động (dùng chung gen + web).
pub const IDLE_HTML: &str = r##"<div class="ic"><svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M20.5 14.6A8.5 8.5 0 0 1 9.4 3.5a.6.6 0 0 0-.8-.7A9.5 9.5 0 1 0 21.2 15.4a.6.6 0 0 0-.7-.8z"/></svg></div><b>Rest in peace</b><p>Doing nothing right now.</p>"##;
