//! Trình sinh trang tĩnh: ghi `index.html` đầy đủ nội dung (SEO, hiện ngay không cần chờ WASM)
//! và sao chép `public/` vào thư mục đầu ra.
//!   cargo run -p gen --release -- dist
mod icons;
mod render;

use std::{fs, io, path::Path};

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() { copy_dir(&src, &dst)?; } else { fs::copy(&src, &dst)?; }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "dist".into());
    let (out, public) = (Path::new(&out), Path::new("public"));
    fs::create_dir_all(out)?;
    if public.exists() { copy_dir(public, out)?; }

    let c = &config::CONFIG;
    let has_bg = !c.bg.is_empty() && (c.bg.starts_with("http") || public.join(c.bg).exists());
    if !c.bg.is_empty() && !has_bg {
        eprintln!("cảnh báo: không thấy public/{} — dùng nền gradient", c.bg);
    }
    let html = render::page(c, has_bg);
    fs::write(out.join("index.html"), &html)?;
    fs::write(out.join("404.html"), &html)?;
    fs::write(out.join(".nojekyll"), "")?;
    eprintln!("index.html: {} bytes", html.len());
    Ok(())
}
