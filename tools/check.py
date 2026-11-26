#!/usr/bin/env python3
"""Kiểm tra tĩnh khi chưa có rustc: cân bằng ngoặc + web-sys features + mod/use cơ bản."""
import re, sys, glob
ok = True
feat_txt = open('crates/web/Cargo.toml').read()
feats = set(re.findall(r'"(\w+)"', feat_txt[feat_txt.index('features'):]))
src = {f: open(f).read() for f in glob.glob('crates/*/src/*.rs')}

def strip(s):
    """Quét một lượt: bỏ chuỗi, raw string, ký tự, comment (an toàn với '"' và lifetimes)."""
    out = []; i = 0; n = len(s)
    while i < n:
        c = s[i]
        if s.startswith('//', i):
            while i < n and s[i] != '\n': i += 1
        elif c == 'r' and re.match(r'r#*"', s[i:i+4]) and (i == 0 or not (s[i-1].isalnum() or s[i-1] == '_')):
            h = re.match(r'r(#*)"', s[i:]).group(1); end = '"' + h; j = s.index(end, i + 2 + len(h)); i = j + len(end); out.append('""')
        elif c == '"':
            i += 1
            while s[i] != '"': i += 2 if s[i] == '\\' else 1
            i += 1; out.append('""')
        elif c == "'" and (re.match(r"'(\\.|[^'\\])'", s[i:i+4])):
            i += len(re.match(r"'(\\.|[^'\\])'", s[i:i+4]).group(0)); out.append("''")
        else:
            out.append(c); i += 1
    return ''.join(out)
for f, s in sorted(src.items()):
    t = strip(s)
    for a, b in ['()', '[]', '{}']:
        if t.count(a) != t.count(b): print(f'BALANCE {f}: {a}{b} {t.count(a)} vs {t.count(b)}'); ok = False

# kiểu web_sys được nhắc trực tiếp
used = set()
for f, s in src.items():
    if 'crates/web' not in f: continue
    for m in re.finditer(r'web_sys::(\w+)', s): used.add(m.group(1))
    for m in re.finditer(r'use web_sys::\{([^}]*)\}', s):
        used |= {x.strip() for x in m.group(1).split(',') if x.strip()}
    for m in re.finditer(r'use web_sys::(\w+);', s): used.add(m.group(1))
# kiểu suy ra từ phương thức
implicit = {
 r'\.style\(\)': 'CssStyleDeclaration', r'\.class_list\(\)': 'DomTokenList', r'get_bounding_client_rect': 'DomRect',
 r'\.children\(\)': 'HtmlCollection', r'\.touches\(\)': 'TouchList', r'\.get\(0\)': 'Touch', r'\.location\(\)': 'Location',
 r'\.performance\(\)': 'Performance', r'\.navigator\(\)': 'Navigator', r'match_media': 'MediaQueryList', r'local_storage': 'Storage',
 r'\.head\(\)': 'HtmlHeadElement', r'query_selector_all': 'NodeList', r'search_params': 'UrlSearchParams', r'Url::new': 'Url',
 r'fetch_with_str': 'Response', r'get_computed_style': 'CssStyleDeclaration', r'Clamped': 'ImageData', r'set_onmessage': 'MessageEvent',
 r'set_onclose': 'CloseEvent', r'closest\(': 'Element', r'\.related_target\(\)': 'EventTarget', r'\.client_x\(\)': 'MouseEvent',
 r'\.pointer_type\(\)': 'PointerEvent', r'\.is_intersecting\(\)': 'IntersectionObserverEntry', r'\.body\(\)': 'HtmlElement',
 r'\.set_volume\(': 'HtmlMediaElement', r'create_linear_gradient': 'CanvasGradient', r'IntersectionObserver::new_with_options': 'IntersectionObserverInit', r'fetch_with_str_and_init': 'RequestInit', r'\.hidden\(\)': 'Document', r'add_event_listener_with_callback_and_add_event_listener_options': 'AddEventListenerOptions',
}
for pat, ty in implicit.items():
    if any(re.search(pat, s) for f, s in src.items() if 'crates/web' in f): used.add(ty)
core = {'Window','Document','Element','Node','EventTarget','Event'}
missing = sorted(u for u in used if u not in feats and u not in ('VisibilityState','window'))
if missing: print('FEATURES missing in Cargo.toml:', missing); ok = False
unused = sorted(f for f in feats if f not in used and f not in core)
print('features không dùng:', unused) if unused else None

# mod khai báo ↔ file tồn tại
lib = src['crates/web/src/lib.rs']
for m in re.findall(r'^mod (\w+);', lib, re.M):
    if f'crates/web/src/{m}.rs' not in src: print('MOD missing file', m); ok = False
for m in re.findall(r'^mod (\w+);', src['crates/gen/src/main.rs'], re.M):
    if f'crates/gen/src/{m}.rs' not in src: print('MOD missing file', m); ok = False
# hàm crate::x::y được gọi có tồn tại
for f, s in src.items():
    for mod, fn in re.findall(r'crate::(\w+)::(\w+)\(', s):
        body = src.get(f'crates/web/src/{mod}.rs', '')
        if not re.search(rf'pub (async )?fn {fn}\b', body): print(f'CALL {f}: crate::{mod}::{fn} not pub fn'); ok = False
print('OK' if ok else 'PROBLEMS')
sys.exit(0 if ok else 1)
