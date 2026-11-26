#!/usr/bin/env python3
"""Mô phỏng `gen` (không cần Rust) để đo CSS/HTML tĩnh: python3 tools/preview.py out_dir [--bg]. Chỉ dùng để test; bản thật là crates/gen."""
import re,sys,os,shutil,random,urllib.parse
out=sys.argv[1]; bg='--bg' in sys.argv
G='crates/gen/'; rd=lambda f:open(G+f,encoding='utf8').read()
icons=dict((m.group(1),m.group(2)) for m in re.finditer(r'\("(\w+)", r####"(.*?)"####, "(#?\w*)"\)',rd('src/icons.rs')))
def ico(n): 
    b=icons[n]; return f'<span class="ico"><svg viewBox="0 0 24 24" aria-hidden="true">{b}</svg></span>'
def enc(s): return urllib.parse.quote(s,safe='')
def flake(col,blur):
    arm='<path d="M0 0V-40M0 -24.8L-11.1 -31.2M0 -24.8L11.1 -31.2"/>'; g=''.join(f'<g transform="rotate({a})">{arm}</g>' for a in range(0,360,60))
    if blur: return f'<svg xmlns="http://www.w3.org/2000/svg" width="92" height="92" viewBox="-58 -58 116 116"><defs><filter id="b" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="{blur}"/></filter></defs><g filter="url(#b)" fill="none" stroke="{col}" stroke-width="5.8" stroke-linecap="round" stroke-linejoin="round">{g}</g></svg>'
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="92" height="92" viewBox="-46 -46 92 92"><g fill="none" stroke="{col}" stroke-width="5.8" stroke-linecap="round" stroke-linejoin="round">{g}</g></svg>'
ds=lambda s:'data:image/svg+xml,'+enc(s)
random.seed(1); fl=''
for i in range(34):
    big=i%7==0; sz=30+random.random()*16 if big else 12+random.random()*12; c=' big' if big else ' far' if i%3==0 else ''
    fl+=f'<i class="flake{c}" style="left:{random.random()*100:.1f}%;--s:{sz:.1f}px;--d:{9+random.random()*9:.1f}s;--dl:-{random.random()*16:.1f}s;--x:{random.random()*160-60:.0f}px"></i>'
pill=lambda l,n:f'<a class="pill" href="#" target="_blank" rel="noopener">{ico(n)}<span>{l}</span></a>'
links=''.join(pill(l,n) for l,n in [('Discord','discord'),('GitHub','github'),('Steam','steam'),('Facebook','facebook')])
team=''.join(f'<div class="trow off"><span>{ico(n)}<s>{n}</s></span></div>' for n in ['facebook','tiktok','discord'])
hb=''.join(f'<div class="hb-box"><span class="hb-ic">{e}</span><div><b>{t}</b><small>{d}</small></div></div>' for e,t,d in [('🎮','Gaming','FPS, Open World, Racing, ...'),('🎧','Music','...'),('🎬','Movie','Romance anime')])
idle='<div class="ic"><svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M20.5 14.6A8.5 8.5 0 0 1 9.4 3.5a.6.6 0 0 0-.8-.7A9.5 9.5 0 1 0 21.2 15.4a.6.6 0 0 0-.7-.8z"/></svg></div><b>Rest in peace</b><p>Doing nothing right now.</p>'
theme='--accent:#bfe0ff;--ac:191,224,255;--gl:143,196,242;--solid:#14284a;--bg:#081120;--sh:8,17,32;--sh1:0.35;--sh2:0.7;--b1:#2f74d8;--b2:#8b5cf6;--b3:#ec6fb4;--b4:#1fb5cc;--tint:rgba(255,255,255,0.07);--blur:blur(9px) saturate(1.8) brightness(1.1);--isz:1.2em;'+f'--flake:url({ds(flake("#fff",0))});--flake-far:url({ds(flake("#fff",7.5))});--flake-big:url({ds(flake("#fff",6))})'
V=dict(THEME_VARS=theme,TITLE='wishly',DESC='wishly',BASE='#081120',FAVICON='data:,',PRELOAD='',FONT_LINKS='',CSS=rd('style.css'),
 BODY_CLASS=' class="has-bg"' if bg else '',BG_STYLE=' style="background-image:url(\'img/bg.jpg\')"' if bg else '',FLAKES=fl,INTRO_NAME='wishly',BANNER_H='184',BANNER_SVG_HIDE='',
 BANNER_IMG='<img class="banner" id="bannerImg" alt="" hidden style="height:184px;object-position:center">',BC0='#12294a',BC1='#4d7fb3',BC2='#dcecff',N1='#c4dbff',N2='#5c9aff',NAME='user',HANDLE='user',
 LOCATION='📍 Việt Nam',QUOTE='“While they\'re out partying btw, ahh almost almost”',LINKS=links,IDLE=idle,TEAM_TITLE='indev',TEAM=team,
 HOBBY=f'<div class="card tile hobby rv" style="--i:3"><div class="hb"><b class="hb-title">Hobby</b><div class="hb-grid">{hb}</div></div></div>',
 SKILLS='<div><div class="n">100%</div><div class="l">Steal code and Vibe code</div><div class="bar" style="width:100%"></div></div>',PLAYER=rd('player.html'),MUSIC=rd('music.html'))
t=re.sub(r'\{\{(\w+)\}\}',lambda m:V[m.group(1)],rd('template.html'))
os.makedirs(out,exist_ok=True); open(out+'/index.html','w',encoding='utf8').write(t)
if bg: os.makedirs(out+'/img',exist_ok=True); shutil.copy('/home/claude/base/img/bg.jpg',out+'/img/bg.jpg')
print('wrote',out,len(t))
