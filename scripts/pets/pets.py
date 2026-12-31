# six animals of our own, 120x120, each a small loop
CSS_PETS='''.pet *{transform-box:fill-box}
.pet .bl{transform-origin:50% 50%;animation:pbl 3.4s linear infinite}
.pet .z,.pet .hrt,.pet .go{opacity:0}
.pet .up,.held .pet .rest,.asleep .pet .legs{display:none}
.held .pet .up{display:inline}
.pet .bd,.pet .hd{transition:transform .5s ease-in-out}
.pet .bd{transform-origin:50% 100%}
.joy .hrt{animation:pdrop 1s ease-out}.joy .hrt.b{animation-delay:.18s}
.asleep .bl{animation:none;transform:scaleY(.12)}
.asleep .z{animation:pz 3s linear infinite}.asleep .z.b{animation-delay:1.5s}
.asleep .pet .m{animation:none}
.asleep .bd.m{animation:pbreath 3.6s ease-in-out infinite!important}
@keyframes pbl{0%,94%,100%{transform:scaleY(1)}97%{transform:scaleY(.08)}}
@keyframes pdrop{0%{transform:translateY(8px);opacity:0}30%{opacity:1}100%{transform:translateY(-14px);opacity:0}}
@keyframes pz{0%{transform:translate(0,6px);opacity:0}25%{opacity:1}100%{transform:translate(9px,-15px);opacity:0}}
@keyframes pbreath{0%,100%{transform:translateY(6px) scale(1.22,.74)}50%{transform:translateY(6px) scale(1.26,.8)}}
@keyframes plift{0%,50%,100%{transform:translateY(0)}25%{transform:translateY(var(--h))}}
/* lamb: flicks an ear and wiggles; walks, rocking from foot to foot; springs up */
.lamb .eL{transform-origin:90% 20%;animation:lear 4s ease-in-out infinite}
.lamb .eR{transform-origin:10% 20%;animation:lear2 4s ease-in-out infinite 1.7s}
.lamb .mo{animation:lchew 1.1s ease-in-out infinite}
.held .lamb .l1{--h:-7px;animation:plift .8s ease-in-out infinite}
.held .lamb .l2{--h:-7px;animation:plift .8s ease-in-out infinite -.4s}
.held .lamb .all{transform-origin:50% 100%;animation:lwalk .8s ease-in-out infinite}
.joy .lamb .all{animation:lspring .9s ease-out}
.asleep .lamb .hd.m{transform:translate(-7px,30px) rotate(-9deg)}
@keyframes lear{0%,70%,100%{transform:rotate(0)}76%,88%{transform:rotate(-24deg)}82%{transform:rotate(8deg)}}
@keyframes lear2{0%,70%,100%{transform:rotate(0)}76%,88%{transform:rotate(24deg)}82%{transform:rotate(-8deg)}}
@keyframes lchew{50%{transform:translate(1.6px,1px)}}
@keyframes lwalk{0%,100%{transform:rotate(-5deg)}25%,75%{transform:translateY(-2px)}50%{transform:rotate(5deg)}}
@keyframes lspring{0%{transform:scaleY(.9)}30%{transform:translateY(-30px) rotate(7deg)}45%{transform:translateY(-30px) rotate(-7deg)}70%{transform:none}80%{transform:translateY(-9px)}100%{transform:none}}
/* dove: bobs her head as doves do; flies with quick beats; a twirl */
.dove .hd{animation:dcoo 3s ease-in-out infinite}
.held .dove .all{animation:dfly .34s ease-in-out infinite}
.held .dove .wL{transform-origin:100% 80%;animation:dflap .34s ease-in-out infinite}
.held .dove .wR{transform-origin:0 80%;animation:dflap2 .34s ease-in-out infinite}
.joy .dove .all{transform-origin:50% 60%;animation:dtwirl 1s ease-in-out}
.asleep .dove .hd.m{transform:translateY(25px) rotate(7deg)}
@keyframes dcoo{0%,40%,100%{transform:none}46%,62%{transform:translate(-4px,3px)}54%,70%{transform:translate(1px,0)}}
@keyframes dfly{50%{transform:translateY(5px)}}
@keyframes dflap{0%,100%{transform:rotate(26deg)}50%{transform:rotate(-38deg)}}
@keyframes dflap2{0%,100%{transform:rotate(-26deg)}50%{transform:rotate(38deg)}}
@keyframes dtwirl{0%,100%{transform:none}30%{transform:translateY(-24px) scaleX(-1)}60%{transform:translateY(-24px) scaleX(1)}}
/* raven: cocks his head, and shrugs a wing; slow, deep beats and a glide; hops sideways */
.raven .hd{transform-origin:50% 90%;animation:rcock 5s ease-in-out infinite}
.raven .fold{transform-origin:20% 20%;animation:rshrug 5s ease-in-out infinite}
.held .raven .all{animation:rfly 1.4s ease-in-out infinite}
.held .raven .wL{transform-origin:100% 70%;animation:rflap 1.4s ease-in-out infinite}
.held .raven .wR{transform-origin:0 70%;animation:rflap2 1.4s ease-in-out infinite}
.joy .raven .all{animation:rhop 1s ease-out}
.asleep .raven .hd.m{transform:translateY(25px) rotate(-10deg)}
@keyframes rcock{0%,26%,100%{transform:rotate(0)}30%,46%{transform:rotate(-17deg)}50%,64%{transform:rotate(15deg)}68%{transform:rotate(0)}}
@keyframes rshrug{0%,82%,100%{transform:none}88%{transform:rotate(-14deg)}94%{transform:rotate(4deg)}}
@keyframes rfly{0%,100%{transform:none}24%{transform:translateY(-9px)}50%{transform:translateY(2px)}}
@keyframes rflap{0%,58%,100%{transform:rotate(4deg)}14%{transform:rotate(34deg)}34%{transform:rotate(-42deg)}}
@keyframes rflap2{0%,58%,100%{transform:rotate(-4deg)}14%{transform:rotate(-34deg)}34%{transform:rotate(42deg)}}
@keyframes rhop{0%,100%{transform:none}22%{transform:translate(-13px,-15px) rotate(-8deg)}44%{transform:translate(-15px,0)}66%{transform:translate(-4px,-13px) rotate(8deg)}88%{transform:none}}
/* a snack before they sleep: they bend to it, and it goes bite by bite */
.pet .snack{opacity:0}
.eating .pet .snack{opacity:1}
.eating .pet .snack.m{animation:sin .5s ease-out both}
.eating .pet .s1.m{animation:sg1 3.6s step-end both}.eating .pet .s2.m{animation:sg2 3.6s step-end both}.eating .pet .s3.m{animation:sg3 3.6s step-end both}
.eating .pet .hd.m{animation:seat 3.6s ease-in-out both}
.eating .donkey .tl.m,.eating .lion .tl.m{animation-duration:.9s}
.eating .lion .maw.m{animation:smaw 3.6s ease-in-out both}
.eating .fish .all.m{animation:sgulp 3.6s ease-in-out both;transform-origin:30% 60%}
.eating .fish .snack.m{animation:none}
.eating .fish .s1.m{animation:sswim1 3.6s linear both}.eating .fish .s2.m{animation:sswim2 3.6s linear both}
.eating .fish .mo.m{transform-origin:50% 0;animation:smouth 3.6s ease-in-out both}
@keyframes sin{0%{transform:translateY(8px);opacity:0}}
@keyframes sg1{0%{opacity:1}34%,100%{opacity:0}}
@keyframes sg2{0%{opacity:1}56%,100%{opacity:0}}
@keyframes sg3{0%{opacity:1}78%,100%{opacity:0}}
@keyframes seat{0%,8%{transform:none}22%{transform:translate(-22px,24px) rotate(-14deg)}32%{transform:translate(-26px,33px) rotate(-20deg)}42%{transform:translate(-22px,25px) rotate(-14deg)}54%{transform:translate(-26px,33px) rotate(-20deg)}64%{transform:translate(-22px,25px) rotate(-14deg)}76%{transform:translate(-26px,33px) rotate(-20deg)}92%,100%{transform:none}}
@keyframes smaw{0%,22%,42%,64%,84%,100%{transform:scaleY(0)}30%,52%,74%{transform:scaleY(1.1)}}
@keyframes sswim1{0%{transform:translate(-34px,6px)}36%{transform:translate(8px,0) scale(1);opacity:1}40%{transform:translate(24px,-4px) scale(.3);opacity:0}100%{opacity:0}}
@keyframes sswim2{0%,30%{transform:translate(-44px,-8px);opacity:0}38%{opacity:1}72%{transform:translate(8px,0) scale(1);opacity:1}76%{transform:translate(24px,-4px) scale(.3);opacity:0}100%{opacity:0}}
@keyframes smouth{0%,28%,44%,64%,80%,100%{transform:none}36%,40%,72%,76%{transform:scale(1.2,2.6)}}
@keyframes sgulp{0%,28%{transform:none}38%{transform:translateX(-10px) rotate(-5deg)}48%,64%{transform:none}74%{transform:translateX(-10px) rotate(-5deg)}86%,100%{transform:none}}
/* so does her olive leaf */
.dove .fallen{opacity:0}
.asleep .dove .leaf,.waking .dove .leaf{opacity:0}
.asleep .dove .fallen,.eating .dove .fallen{opacity:1}.eating .dove .leaf{opacity:0}
.eating .dove .fallen.m{animation:dfall 1.2s ease-in-out both}
.waking .dove .hd.m{animation:dbend 1.1s ease-in-out both}
.waking .dove .leaf.m{animation:rgot 1.1s step-end both}
.waking .dove .fallen.m{animation:rgone 1.1s step-end both}
@keyframes dfall{0%{transform:translate(34px,-34px)}30%{transform:translate(4px,-22px) rotate(-26deg)}60%{transform:translate(18px,-10px) rotate(18deg)}100%{transform:none}}
@keyframes dbend{0%{transform:translateY(25px) rotate(7deg)}20%{transform:none}45%,55%{transform:translate(-24px,34px) rotate(-20deg)}85%,100%{transform:none}}
/* his bread falls as he drops off, and he bends for it when he wakes */
.raven .fallen{opacity:0}
.asleep .raven .bread,.waking .raven .bread{opacity:0}
.asleep .raven .fallen,.eating .raven .fallen{opacity:1}.eating .raven .bread{opacity:0}
.eating .raven .fallen.m{animation:rfall .7s ease-in both}
.waking .raven .hd.m{animation:rbend 1.1s ease-in-out both}
.waking .raven .bread.m{animation:rgot 1.1s step-end both}
.waking .raven .fallen.m{animation:rgone 1.1s step-end both}
.pet .crumbs{opacity:0}.eating .raven .crumbs.m{animation:rcrumb 3.6s step-end both}.asleep .raven .crumbs{opacity:1}
@keyframes rcrumb{0%{opacity:0}32%,100%{opacity:1}}
@keyframes rfall{0%{transform:translate(38px,-32px)}55%{transform:translate(6px,0) rotate(-30deg)}72%{transform:translate(2px,-7px) rotate(-12deg)}100%{transform:none}}
@keyframes rbend{0%{transform:translateY(25px) rotate(-10deg)}20%{transform:rotate(0)}45%,55%{transform:translate(-26px,33px) rotate(-22deg)}85%,100%{transform:none}}
@keyframes rgot{0%{opacity:0}50%,100%{opacity:1}}
@keyframes rgone{0%{opacity:1}50%,100%{opacity:0}}
/* donkey: one ear, then the other, a slow swish; leans back and is dragged; a kick */
.donkey .eL{transform-origin:70% 100%;animation:de1 5.4s ease-in-out infinite}
.donkey .eR{transform-origin:30% 100%;animation:de2 5.4s ease-in-out infinite}
.donkey .tl{transform-origin:0 100%;animation:dswish 3s ease-in-out infinite}
.held .donkey .all{transform-origin:50% 100%;animation:ddrag .3s linear infinite}
.held .donkey .l1,.held .donkey .l2{transform-origin:50% 0;transform:rotate(38deg) translateY(2px)}
.held .donkey .eL,.held .donkey .eR{animation:none;transform:rotate(30deg)}
.held .donkey .hd{transform:rotate(-12deg)}
.held .donkey .go{animation:ddust .8s linear infinite}.held .donkey .go.b{animation-delay:.27s}.held .donkey .go.c{animation-delay:.53s}
.joy .donkey .all{transform-origin:35% 100%;animation:dkick .95s ease-out}
.joy .donkey .l2{transform-origin:50% 0;animation:dleg .95s ease-out}
.asleep .donkey .hd.m{transform:translate(-6px,29px) rotate(-7deg)}
.asleep .donkey .eL.m{transform:rotate(-52deg)}.asleep .donkey .eR.m{transform:rotate(48deg)}
@keyframes de1{0%,30%,100%{transform:none}38%,50%{transform:rotate(-34deg)}}
@keyframes de2{0%,62%,100%{transform:none}70%,84%{transform:rotate(34deg)}}
@keyframes dswish{0%,100%{transform:rotate(-8deg)}50%{transform:rotate(30deg)}}
@keyframes ddrag{0%,100%{transform:rotate(17deg)}50%{transform:rotate(17deg) translate(-1.5px,-1.2px)}}
@keyframes ddust{0%{transform:translate(0,0) scale(.5);opacity:.95}100%{transform:translate(30px,-10px) scale(1.6);opacity:0}}
@keyframes dkick{0%,100%{transform:none}30%,52%{transform:rotate(-20deg) translateY(-6px)}76%{transform:rotate(4deg)}}
@keyframes dleg{0%,100%{transform:none}30%,52%{transform:rotate(-62deg)}}
/* lion: a tail that never quite rests, and a yawn; runs in bounds; roars */
.lion .tl{transform-origin:0 100%;animation:ltail 2.2s ease-in-out infinite}
.lion .maw{transform-origin:50% 0;transform:scaleY(0);animation:lyawn 8s ease-in-out infinite}
.held .lion .all{transform-origin:50% 100%;animation:lrun .4s ease-in-out infinite}
.held .lion .l1{--h:-13px;animation:lpaw .4s ease-in-out infinite}
.held .lion .l2{--h:-13px;animation:lpaw .4s ease-in-out infinite -.2s}
.held .lion .mane{transform-origin:50% 60%;animation:lmane .4s ease-in-out infinite}
.joy .lion .maw{animation:lroar 1s ease-out}.joy .lion .mane{transform-origin:50% 50%;animation:lbig 1s ease-out}
.asleep .lion .hd.m{transform:translate(-5px,27px) rotate(-6deg)}
@keyframes ltail{50%{transform:rotate(34deg)}}
@keyframes lyawn{0%,76%,100%{transform:scaleY(0)}82%,92%{transform:scaleY(1)}}
@keyframes lrun{0%,100%{transform:scale(1.07,.9)}50%{transform:translateY(-13px) scale(.95,1.07)}}
@keyframes lpaw{0%,100%{transform:translate(-5px,0)}50%{transform:translate(7px,-10px)}}
@keyframes lmane{0%,100%{transform:scale(1.02,.96)}50%{transform:scale(1.12,1.06)}}
@keyframes lroar{0%,100%{transform:scaleY(0)}20%,70%{transform:scaleY(1.45)}}
@keyframes lbig{0%,100%{transform:scale(1)}20%,70%{transform:scale(1.18)}32%,54%{transform:scale(1.13)}}
/* great fish: hangs in the water and spouts; swims from the tail; leaps */
.fish .all{animation:ffloat 4.2s ease-in-out infinite}
.fish .tl{transform-origin:0 50%;animation:ftail 2.6s ease-in-out infinite}
.fish .fin{transform-origin:10% 10%;animation:ffin 1.9s ease-in-out infinite}
.fish .drop{animation:pdrop 2.8s ease-out infinite}.fish .d2{animation-delay:.35s}.fish .d3{animation-delay:.7s}
.held .fish .all{transform-origin:30% 50%;animation:fswim .8s ease-in-out infinite}
.held .fish .tl{animation:ftail2 .8s ease-in-out infinite}
.held .fish .fin{animation:ffin .4s ease-in-out infinite}
.held .fish .drop{animation:ftrail .9s linear infinite}.held .fish .d2{animation-delay:.3s}.held .fish .d3{animation-delay:.6s}
.joy .fish .all{transform-origin:50% 60%;animation:fleap 1.05s ease-in-out}
.asleep .fish .all.m{transform:translateY(16px) rotate(-9deg)}
.asleep .fish .drop.m{opacity:0}
.asleep .fish .bd.m{animation:fbreath 3.6s ease-in-out infinite!important}
@keyframes fbreath{50%{transform:scale(1.03,.95)}}
@keyframes ffloat{50%{transform:translateY(-6px)}}
@keyframes ftail{0%,100%{transform:scaleX(1)}50%{transform:scaleX(.74)}}
@keyframes ftail2{0%,100%{transform:scaleX(1.1) rotate(12deg)}50%{transform:scaleX(.55) rotate(-14deg)}}
@keyframes ffin{50%{transform:rotate(-30deg)}}
@keyframes fswim{0%,100%{transform:rotate(-6deg) translateY(3px)}50%{transform:rotate(5deg) translateY(-3px)}}
@keyframes ftrail{0%{transform:translate(0,40px);opacity:0}20%{opacity:1}100%{transform:translate(74px,30px);opacity:0}}
@keyframes fleap{0%,100%{transform:none}25%{transform:translate(-4px,-26px) rotate(26deg)}55%{transform:translate(-8px,-32px) rotate(-6deg)}80%{transform:translate(-4px,-4px) rotate(-30deg)}}
@media (prefers-reduced-motion: reduce){.pet *{animation:none!important}}'''
def eyes(x1,x2,y,r=6.4,c='#2b2430'):
    e=lambda x:f'<ellipse cx="{x}" cy="{y}" rx="{r}" ry="{r*1.15}" fill="{c}"></ellipse><circle cx="{x-r*.32}" cy="{y-r*.42}" r="{r*.36}" fill="#fff"></circle><circle cx="{x+r*.35}" cy="{y+r*.45}" r="{r*.18}" fill="#fff" opacity=".8"></circle>'
    return f'<g class="bl">{e(x1)}</g><g class="bl">{e(x2)}</g>'
blush=lambda x1,x2,y,c='#f4a3a0':f'<ellipse cx="{x1}" cy="{y}" rx="5" ry="3" fill="{c}" opacity=".75"></ellipse><ellipse cx="{x2}" cy="{y}" rx="5" ry="3" fill="{c}" opacity=".75"></ellipse>'
Z='<text class="z" x="92" y="28" font-size="15" font-weight="700" fill="#5e5e5e" font-family="Inter,sans-serif">z</text><text class="z b" x="98" y="22" font-size="11" font-weight="700" fill="#5e5e5e" font-family="Inter,sans-serif">z</text><path class="hrt" d="M20 22c-4-5-10 0-6 5l6 6 6-6c4-5-2-10-6-5z" fill="#e8697a"></path><path class="hrt b" d="M102 16c-3-4-8 0-5 4l5 5 5-5c3-4-2-8-5-4z" fill="#e8697a"></path>'
def _snacks():
    g=lambda k,x:f'<g class="{k} m"><path d="M{x} 113q-4-10-7-14 7 3 8 10 0-12 2-18 4 7 2 17 3-8 8-10-4 6-6 15z" fill="#6fa53c"></path></g>'
    seed=lambda k,pts:f'<g class="{k} m">'+''.join(f'<ellipse cx="{x}" cy="{y}" rx="2.6" ry="1.9" fill="{f}"></ellipse>' for x,y,f in pts)+'</g>'
    small=lambda k,y:f'<g class="{k} m"><path d="M4 {y}q8-7 17 0-9 7-17 0z" fill="#f2955a"></path><path d="M6 {y}l-7-5v10z" fill="#e07d3e"></path><circle cx="16" cy="{y-1}" r="1.3" fill="#2b2430"></circle></g>'
    w=lambda i:f'<g class="snack m">{i}</g>'
    seeds=w(seed('s1',[(8,110,'#c99a4b'),(15,113,'#b5813a')])+seed('s2',[(21,109,'#c99a4b'),(27,113,'#a8742f')])+seed('s3',[(12,106,'#b5813a'),(33,110,'#c99a4b')]))
    clover='<circle cx="25" cy="98" r="3.4" fill="#f6b8c8"></circle><circle cx="25" cy="98" r="1.4" fill="#f2d05c"></circle>'
    meat=('<g><rect x="2" y="103" width="34" height="5" rx="2.500" fill="#f3ead8"></rect><circle cx="3" cy="102.500" r="3.4" fill="#f3ead8"></circle><circle cx="3" cy="108.500" r="3.4" fill="#f3ead8"></circle><circle cx="36" cy="102.500" r="3.4" fill="#f3ead8"></circle><circle cx="36" cy="108.500" r="3.4" fill="#f3ead8"></circle></g>'
      '<g class="s3 m"><ellipse cx="14" cy="105" rx="7" ry="8" fill="#c4574a"></ellipse></g><g class="s2 m"><ellipse cx="20" cy="105" rx="8" ry="9.500" fill="#c4574a"></ellipse></g><g class="s1 m"><ellipse cx="25" cy="105" rx="7" ry="8" fill="#c4574a"></ellipse><path d="M20 99q6-2 9 3" fill="none" stroke="#e58c7d" stroke-width="2.200" stroke-linecap="round"></path></g>')
    return dict(lamb=w(g('s1',12)+g('s2',21)+f'<g class="s3 m">{clover}<path d="M25 101v12" stroke="#6fa53c" stroke-width="2"></path></g>'),dove=seeds,raven='',donkey=w(g('s1',10)+g('s2',20)+g('s3',30)),lion=w(meat),fish=f'<g class="snack m">{small("s1",76)}{small("s2",72)}</g>')
SNACK=_snacks()
def wrap(kind,inner,label,s=120,shadow=True):
    import re
    inner=re.sub(r'class="(?!up|rest|go|legs)([^"]+)"',r'class="\1 m"',inner)
    sh='<ellipse cx="60" cy="112" rx="28" ry="4.5" fill="#000" opacity=".12"></ellipse>' if shadow else ''
    return f'<svg class="pet {kind}" width="{s}" height="{s}" viewBox="0 0 120 120" role="img" aria-label="{label}" style="overflow:visible;display:block">{sh}<g class="all m">{inner}{SNACK[kind]}</g>{Z}</svg>'
c=lambda x,y,r,f:f'<circle cx="{x}" cy="{y}" r="{r}" fill="{f}"></circle>'
def WG(f,st,f2,big=0):
    # wings held out to each side, seen as it flies
    L='M42 84Q22 88 4 70-6 56-4 44q8 9 16 10-2-6 0-12 8 12 18 16 10 6 14 14z' if big else 'M42 84Q24 88 10 72 2 60 6 48q9 9 18 12 12 5 18 14z'
    one=lambda cl,tr:f'<g class="up"><g transform="{tr}"><g class="{cl}"><path d="{L}" fill="{f}" stroke="{st}" stroke-width="1.5" stroke-linejoin="round"></path></g></g></g>'
    return one('wL','')+one('wL','matrix(-1 0 0 1 120 0)')
DUST=''.join(f'<circle class="go {k}" cx="{x}" cy="109" r="5" fill="#cbbfa9"></circle>' for k,x in [('',52),('b',64),('c',78)])
DL=lambda cl,x,f:f'<g class="{cl}"><rect x="{x}" y="96" width="10" height="16" rx="4" fill="{f}"></rect><path d="M{x} 109h10v3q-5 2-10 0z" fill="#4b4650"></path></g>'
def lamb(s=120):
    w='#fbf6ec'; w2='#ece2d0'; f='#e7c9a9'
    wool=''.join(c(x,y,r,w2) for x,y,r in [(38,90,13),(82,90,13),(60,97,15)])+''.join(c(x,y,r,w) for x,y,r in [(42,85,14),(60,82,17),(78,85,14),(50,94,12),(70,94,12)])
    top=''.join(c(x,y,r,w) for x,y,r in [(36,37,12),(48,27,13),(62,24,13),(75,28,12),(84,38,11)])
    return wrap('lamb',f'<g class="legs"><rect class="l1" x="43" y="98" width="9" height="14" rx="4.5" fill="#8a6a52"></rect><rect class="l2" x="68" y="98" width="9" height="14" rx="4.5" fill="#8a6a52"></rect></g><g class="bd">{wool}</g><g class="hd"><ellipse class="eL" cx="29" cy="54" rx="12" ry="6.5" fill="{f}"></ellipse><ellipse class="eR" cx="91" cy="54" rx="12" ry="6.5" fill="{f}"></ellipse><ellipse cx="60" cy="54" rx="27" ry="25" fill="{f}"></ellipse>{top}{eyes(49,71,55)}{blush(41,79,65)}<path d="M57 65.5h6l-3 3.4z" fill="#7a5644"></path><path class="mo" d="M55.5 70.5q4.5 3.6 9 0" fill="none" stroke="#7a5644" stroke-width="1.8" stroke-linecap="round"></path></g>','A lamb',s)
def dove(s=120):
    w='#ffffff'; g='#dfe6ef'
    return wrap('dove',f'{WG(w,"#c3cfdd",g)}<path class="tl" d="M84 84q18-3 24-14-2 20-20 26z" fill="{g}"></path><g class="bd"><ellipse cx="60" cy="86" rx="29" ry="22" fill="{w}" stroke="#ccd6e2" stroke-width="1.6"></ellipse><path class="rest" d="M58 78q24-7 34 4-7 17-25 15-11-3-9-19z" fill="{g}" stroke="#c3cfdd" stroke-width="1.4"></path></g><g class="hd"><circle cx="52" cy="50" r="28" fill="{w}" stroke="#ccd6e2" stroke-width="1.6"></circle>{eyes(42,64,50)}{blush(35,71,60)}<path d="M48 57h10l-5 7z" fill="#f0a24a"></path><g class="leaf"><path d="M54 63q14 7 27 1" fill="none" stroke="#6f8f3d" stroke-width="2.4" stroke-linecap="round"></path><path d="M62 65q0-9 9-10 1 8-9 10z" fill="#86aa4a"></path><path d="M68 67q8 1 9 10-9 0-9-10z" fill="#9bbd5c"></path><path d="M76 65q1-8 11-8-1 8-11 8z" fill="#86aa4a"></path></g></g><g class="legs"><path class="rest" d="M52 106v6M66 106v6" stroke="#f0a24a" stroke-width="3" stroke-linecap="round"></path></g><g transform="translate(-52,41)"><g class="fallen"><path d="M54 63q14 7 27 1" fill="none" stroke="#6f8f3d" stroke-width="2.4" stroke-linecap="round"></path><path d="M62 65q0-9 9-10 1 8-9 10z" fill="#86aa4a"></path><path d="M68 67q8 1 9 10-9 0-9-10z" fill="#9bbd5c"></path><path d="M76 65q1-8 11-8-1 8-11 8z" fill="#86aa4a"></path></g></g>','A dove with an olive leaf',s)
def raven(s=120):
    k='#3b4160'; k2='#2c3150'
    return wrap('raven',f'{WG(k,k2,k2,1)}<g class="legs"><path class="rest" d="M51 102v10M68 102v10" stroke="#8b8fa8" stroke-width="3.2" stroke-linecap="round"></path></g><path class="tl" d="M80 88l25 5-22 11z" fill="{k2}"></path><g class="bd"><ellipse cx="60" cy="86" rx="27" ry="21" fill="{k}"></ellipse><ellipse cx="55" cy="90" rx="15" ry="13" fill="#59608a"></ellipse><g class="rest"><path class="fold" d="M64 76q22-3 28 9-8 14-24 10-8-5-4-19z" fill="{k2}"></path></g></g><g class="hd"><circle cx="56" cy="48" r="28" fill="{k}"></circle><path d="M48 22q3-12 9-10-1 5 3 4 5-3 6 2-1 6-7 7z" fill="{k}"></path><circle cx="45" cy="49" r="10" fill="#eef0fa"></circle><circle cx="68" cy="49" r="10" fill="#eef0fa"></circle>{eyes(46,67,50,5.6)}<path d="M49 59h15l-7.5 10z" fill="#e8b04c"></path><g class="bread"><ellipse cx="57" cy="72" rx="13" ry="7.5" fill="#d99a52"></ellipse><path d="M49 70l5 4M56 68l5 5M63 68l3 4" stroke="#b97a36" stroke-width="1.8" stroke-linecap="round"></path></g></g><g transform="translate(-38,34)"><g class="fallen"><ellipse cx="57" cy="72" rx="13" ry="7.5" fill="#d99a52"></ellipse><path d="M49 70l5 4M56 68l5 5M63 68l3 4" stroke="#b97a36" stroke-width="1.8" stroke-linecap="round"></path></g><g class="crumbs" fill="#d99a52"><circle cx="44" cy="79" r="1.7"></circle><circle cx="70" cy="79" r="1.5"></circle><circle cx="74" cy="76" r="1.3"></circle></g></g>','A raven with bread',s)
def donkey(s=120):
    g='#9a9aa6'; g2='#85858f'; m='#e9e4df'
    return wrap('donkey',f'{DUST}<g class="legs">{DL("l1",42,g2)}{DL("l2",68,g2)}</g><g class="tl"><path d="M84 88q15 1 17-12" fill="none" stroke="{g2}" stroke-width="4" stroke-linecap="round"></path><circle cx="101" cy="75" r="4.6" fill="#4b4650"></circle></g><g class="bd"><ellipse cx="60" cy="88" rx="26" ry="17" fill="{g}"></ellipse></g><g class="hd"><g class="eL"><path d="M44 36q-15-24-6-33 13 4 17 28z" fill="{g}"></path><path d="M44 30q-8-14-4-20 7 5 9 18z" fill="#f0c3bd"></path></g><g class="eR"><path d="M76 36q15-24 6-33-13 4-17 28z" fill="{g}"></path><path d="M76 30q8-14 4-20-7 5-9 18z" fill="#f0c3bd"></path></g><ellipse cx="60" cy="52" rx="28" ry="26" fill="{g}"></ellipse><path d="M53 28q7-9 14 0-1 11-7 13-6-2-7-13z" fill="#4b4650"></path><ellipse cx="60" cy="67" rx="20" ry="13" fill="{m}"></ellipse>{eyes(47,73,50)}<ellipse cx="53" cy="65" rx="2" ry="2.8" fill="#8d8580"></ellipse><ellipse cx="67" cy="65" rx="2" ry="2.8" fill="#8d8580"></ellipse><path d="M53 72q7 5 14 0" fill="none" stroke="#8d8580" stroke-width="2" stroke-linecap="round"></path>{blush(37,83,60)}</g>','A donkey',s)
def lion(s=120):
    import math
    y='#f3c46b'; mn='#c9772e'; mn2='#b36526'
    mane=''.join(c(60+31*math.cos(a*math.pi/6),50+29*math.sin(a*math.pi/6),11,mn if a%2 else mn2) for a in range(12))
    return wrap('lion',f'<g class="tl"><path d="M82 94q21 0 20-20" fill="none" stroke="{y}" stroke-width="5" stroke-linecap="round"></path><circle cx="102" cy="72" r="6.5" fill="{mn}"></circle></g><g class="bd"><ellipse cx="60" cy="92" rx="24" ry="17" fill="{y}"></ellipse><ellipse cx="60" cy="96" rx="13" ry="11" fill="#fbe3b0"></ellipse></g><ellipse class="l1" cx="46" cy="108" rx="9" ry="5.5" fill="{y}"></ellipse><ellipse class="l2" cx="74" cy="108" rx="9" ry="5.5" fill="{y}"></ellipse><g class="hd"><g class="mane">{mane}<circle cx="60" cy="50" r="31" fill="{mn}"></circle></g><circle class="eL" cx="39" cy="28" r="8" fill="{y}"></circle><circle class="eR" cx="81" cy="28" r="8" fill="{y}"></circle><ellipse cx="60" cy="52" rx="26" ry="24" fill="{y}"></ellipse>{eyes(49,71,49)}{blush(41,79,59,'#ef9a6a')}<ellipse cx="60" cy="62" rx="10.5" ry="7.5" fill="#fbe3b0"></ellipse><g class="maw"><path d="M53 62q7 3 14 0 0 11-7 12-7-1-7-12z" fill="#7a2f2a"></path><path d="M55.500 70q4.500-3 9 0-1.500 4-4.500 4t-4.500-4z" fill="#e8848a"></path></g><path d="M56 57.5h8l-4 4.4z" fill="#7a4a2a"></path><path d="M60 62q-3.500 4.500-7 1.500M60 62q3.500 4.500 7 1.500" fill="none" stroke="#7a4a2a" stroke-width="1.8" stroke-linecap="round"></path></g>','A lion',s)
def fish(s=120):
    b='#4f8fc7'; b2='#3b76ab'
    return wrap('fish',f'<g><circle class="drop" cx="56" cy="22" r="3.6" fill="#9fd0f0"></circle><circle class="drop d2" cx="47" cy="18" r="2.8" fill="#9fd0f0"></circle><circle class="drop d3" cx="65" cy="17" r="2.8" fill="#9fd0f0"></circle></g><g class="tl"><path d="M90 74q9-3 13-17 5-1 8 5 5-4 8-1-1 15-13 20-8 5-16 3z" fill="{b2}"></path></g><g class="bd"><path d="M12 70q0-37 43-37 41 0 45 37-3 33-45 33-43 0-43-33z" fill="{b}"></path><path d="M14 80q39 14 82 1-7 22-41 22-34 0-41-23z" fill="#e6f1f8"></path><path d="M28 88q26 7 56 0M36 95q18 4 40 0" fill="none" stroke="#c0d8e8" stroke-width="1.8" stroke-linecap="round"></path></g><path class="fin" d="M62 82q16 1 20 14-14 4-22-4z" fill="{b2}"></path>{eyes(31,63,64)}{blush(23,72,74,'#f2a7b0')}<path class="mo" d="M41 73q6 5 12 0" fill="none" stroke="#24435f" stroke-width="2.2" stroke-linecap="round"></path>','A great fish',s)
PETS=[('lamb','Lamb',lamb,'David rescued one from a lion','1 Samuel 17:34–35','walks'),('dove','Dove',dove,'She brought Noah an olive leaf','Genesis 8:11','flies, quick and light'),('raven','Raven',raven,'Ravens brought Elijah his bread','1 Kings 17:6','flies, slow and wide'),('donkey','Donkey',donkey,'She spoke to Balaam','Numbers 22:28','digs in its feet and is dragged'),('lion','Lion',lion,'He kept his mouth shut for Daniel','Daniel 6:22','runs'),('fish','Great fish',fish,'Jonah spent three days inside','Jonah 1:17','swims')]
