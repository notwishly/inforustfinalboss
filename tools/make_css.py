#!/usr/bin/env python3
"""Sinh crates/gen/style.css từ CSS gốc + các bản vá tối ưu (đã có số đo). Chạy lại được; kết quả đã commit."""
import re, sys
src = open(sys.argv[1], encoding='utf8').read()
css = src
def rep(old, new, n=1):
    global css
    c = css.count(old); assert c >= 1 and (n == 0 or c == n), f'patch miss ({c}x): {old[:70]}'
    css = css.replace(old, new)
def rx(pat, new, minimum=1):
    global css
    css, c = re.subn(pat, new, css); assert c >= minimum, f'regex miss: {pat}'

# --- 1. trạng thái vào trang: class `in` trên <html> (CSS thuần, không cần JS/WASM để mở trang) ---
rep('body:has(#intro:not(.hide)){overflow:hidden}', 'html:not(.in) body{overflow:hidden}')
rep('main:not(.show){visibility:hidden}', 'html:not(.in) main{visibility:hidden}')
rx(r'html\.lite main\.show', 'html.lite.in main')
rx(r'main\.show', 'html.in main')
rx(r'#intro\.hide', 'html.in #intro')
rx(r'\.player\.show', 'html.in .player')
rep('.team-list .trow:not(.sr-in),.hb-grid .hb-box:not(.sr-in){opacity:0;pointer-events:none}',
    'html.wasm .team-list .trow:not(.sr-in),html.wasm .hb-grid .hb-box:not(.sr-in){opacity:0;pointer-events:none}')

# --- 2. Chấm trạng thái: box-shadow animation (main-thread, re-raster cả thẻ kính) -> vòng transform/opacity (compositor) ---
rep('.status::before{content:"";width:7px;height:7px;border-radius:50%;background:var(--st);animation:pulse 2.4s infinite}',
    '.status{position:relative}.status::before{content:"";width:7px;height:7px;border-radius:50%;background:var(--st);position:relative;z-index:1}'
    '.status::after{content:"";position:absolute;left:11px;top:50%;width:var(--ds,7px);height:var(--ds,7px);margin-top:calc(var(--ds,7px) / -2);border-radius:50%;background:var(--st);opacity:0;pointer-events:none;will-change:transform,opacity;animation:ringp 2.4s infinite}'
    '.status[data-st=online]{--ds:9px}.status[data-st=idle]::after,.status[data-st=dnd]::after,.status[data-st=offline]::after{display:none}'
    '@keyframes ringp{0%{transform:scale(1);opacity:1}70%,100%{transform:scale(2.6);opacity:0}}')
rep('@keyframes pulse{0%{box-shadow:0 0 0 0 var(--st)}70%,100%{box-shadow:0 0 0 7px transparent}}', '')
rx(r'html\.ultra \.status::before\{animation:none\}', 'html.ultra .status::after{animation:none}')
rx(r'\.avatar::before,\.avatar::after,\.playing \.pcover\{animation:none!important\}', '.avatar::before,.avatar::after,.playing .pcover,.status::after,.playing .pw::after{animation:none!important}', 0) if False else None
rep('.bg::before,.btn,.dname,.status::before,', '.bg::before,.btn,.dname,.status::after,.playing .pw::after,')

# --- 3. Nút phát: vòng sóng bằng pseudo-element riêng (không animate box-shadow trong thẻ kính) ---
rep('.playing .play{animation:playPulse 2.6s ease-out infinite}',
    '.pw{position:relative;isolation:isolate;display:grid}'
    '.playing .pw::after{content:"";position:absolute;inset:0;z-index:-1;border-radius:50%;background:rgba(255,255,255,.38);pointer-events:none;will-change:transform,opacity;animation:ringq 2.6s ease-out infinite}'
    '@keyframes ringq{0%{transform:scale(1);opacity:1}70%,100%{transform:scale(1.65);opacity:0}}')
css = re.sub(r'@keyframes playPulse\{.*?\}\}\n?', '', css, flags=re.S)
assert 'playPulse' not in css

# --- 4. Tên chạy gradient: tự có layer riêng để mỗi khung chỉ re-raster vài trăm px thay vì cả thẻ ---
rep('.dname{--n1:#a78bfa;', '.dname{display:inline-block;will-change:transform;--n1:#a78bfa;')
rep('html.lite .btn,html.lite .dname{animation:none}', 'html.lite .btn,html.lite .dname{animation:none}html.lite .dname{will-change:auto}')

# --- 5. Bông tuyết: làm mờ "nướng" vào sprite (raster 1 lần) thay vì filter:blur trên phần tử đang animate ---
rep('.flake{position:absolute;', '.flake{will-change:transform;position:absolute;')
rep('.flake.far{filter:blur(1.5px);opacity:.5}', '.flake.far{background-image:var(--flake-far);opacity:.5}')
rep('.flake.big{filter:blur(2.5px);opacity:.38}', '.flake.big{background-image:var(--flake-big);opacity:.38}')

# --- 6. Tuyết đọng: canvas nhỏ gắn vào từng phần tử (cuộn cùng phần tử, commit vài KB) thay cho 1 canvas cỡ cả trang ---
rep('.snowcv{transition:opacity .35s}', '.sc{position:absolute;left:0;pointer-events:none;z-index:3;transition:opacity .35s}')
rep('html.rs .snowcv{opacity:0;transition:none}', 'html.rs .sc{opacity:0;transition:none}')
rep('.nameside{display:flex;width:fit-content;max-width:100%;height:38px;align-items:center;margin:0 0 16px;border-radius:12px;background:rgba(255,255,255,.07);border:1px solid var(--line);overflow:hidden}',
    '.nameside{display:flex;width:fit-content;max-width:100%;height:38px;align-items:center;margin:0 0 16px;border-radius:12px;background:rgba(255,255,255,.07);border:1px solid var(--line)}')
rep('.hobby{grid-column:span 2;overflow:hidden}', '.hobby{grid-column:span 2}')

# --- 7. Tầng Lite/Ultra: đóng băng nền trôi (backdrop-filter phải blur lại mỗi khung nếu nền chuyển động) ---
css += '\nhtml.gone #intro{display:none}\nhtml.lite .bg::before{animation:none;will-change:auto}\nhtml.lite .flake{will-change:auto}\n'

# --- nén nhẹ: bỏ comment + khoảng trắng đầu/cuối dòng (không đụng chuỗi/data-URI) ---
css = re.sub(r'/\*.*?\*/', '', css, flags=re.S)
css = '\n'.join(l.strip() for l in css.split('\n') if l.strip())
open(sys.argv[2], 'w', encoding='utf8').write(css + '\n')
print('style.css', len(css), 'bytes')
