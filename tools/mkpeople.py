# Everyone the Bible names, from STEPBible's TIPNR (CC BY 4.0, STEPBible.org /
# Tyndale House, Cambridge), and where each stands on the family tree.
#   python3 tools/mkpeople.py "TIPNR ....txt" crates/bible-core/data/people.tsv.gz "Translators Amalgamated OT+NT"
#
# Only the data: names, family, time, tribe and verses. Never the @Briefest,
# @Brief, @Short or @Article lines: TIPNR's header says they were adapted from
# an AI's output.
#
# Someone is TIPNR's own entry, never a name: 29 people are called Zechariah.
# One line each, tab-separated:
#   id  name  other-names  kind  sex  role  era  tribe  parents  mates  siblings  x  y
#   tree-parent  second-parent  flags  layer  refs
# People point at each other by line number; "?" after one is TIPNR's own
# doubt, "a" an ancestor rather than a parent.
import collections as C, gzip, os, re, sys
sys.setrecursionlimit(20000)
STEP = dict(Gen="Gen",Exo="Exod",Lev="Lev",Num="Num",Deu="Deut",Jos="Josh",Jdg="Judg",Rut="Ruth",
 **{"1Sa":"1Sam","2Sa":"2Sam","1Ki":"1Kgs","2Ki":"2Kgs","1Ch":"1Chr","2Ch":"2Chr"},Ezr="Ezra",Neh="Neh",
 Est="Esth",Job="Job",Psa="Ps",Pro="Prov",Ecc="Eccl",Sng="Song",Isa="Isa",Jer="Jer",Lam="Lam",Ezk="Ezek",
 Dan="Dan",Hos="Hos",Jol="Joel",Amo="Amos",Oba="Obad",Jon="Jonah",Mic="Mic",Nam="Nah",Hab="Hab",Zep="Zeph",
 Hag="Hag",Zec="Zech",Mal="Mal",Mat="Matt",Mrk="Mark",Luk="Luke",Jhn="John",Act="Acts",Rom="Rom",
 **{"1Co":"1Cor","2Co":"2Cor"},Gal="Gal",Eph="Eph",Php="Phil",Col="Col",**{"1Th":"1Thess","2Th":"2Thess",
 "1Ti":"1Tim","2Ti":"2Tim"},Tit="Titus",Phm="Phlm",Heb="Heb",Jas="Jas",**{"1Pe":"1Pet","2Pe":"2Pet",
 "1Jn":"1John","2Jn":"2John","3Jn":"3John"},Jud="Jude",Rev="Rev")
BOOKS = list(STEP)

# ---- read TIPNR ----
P = {}; sec = ''; cur = None
for i, l in enumerate(open(sys.argv[1], encoding='utf8').read().split('\n')):
    if l.startswith('$='):
        sec = l.split('=')[-1].strip().split('\t')[0].strip(); cur = None; continue
    if l.startswith('$'): continue
    f = l.split('\t')
    if '@' in f[0] and '=' in f[0] and not l.startswith(('–', '@')) and i > 160 and len(f) > 8:
        k = f[0].split('=')[0]
        cur = dict(desc=f[1], par=f[2], sib=f[3], mate=f[4], kids=f[5], tribe=f[6], type=f[8].strip(), sec=sec, all='', names=C.Counter(), kjv=C.Counter())
        P[k] = cur
    # "sons of Belial" are worthless men, not Satan: that word's verses aren't his
    elif cur and l.startswith('–') and not l.startswith('– Total') and len(f) > 4 and '.' in f[4] and '«H1100=' not in f[2]:
        cur['all'] += '; ' + f[4]
        # the other names it goes by there: "Jacob|Israel@Gen.25.26-Rev"
        n = f[1].split('|')[0].split('@')[0] if '|' in f[1] else k.split('@')[0]
        cur['names'][n] += len(f[4].split(';'))
        # and what the King James calls them: "Isaiah =ESV,NIV; Esaias =KJV"
        for part in f[3].split(';'):
            m = re.match(r"\s*([A-Z][A-Za-z'’\- ]+?)\s*=[A-Z,]*KJV", part)
            if m: cur['kjv'][m[1]] += 1

# ---- what the text doesn't say ----
# TIPNR gives these as if settled; they are readings, so they carry its "?"
# (a pastor's list, 29 December 2026)
def doubt(k, field, other):
    k = next(x for x in P if x.startswith(k + '@') or x.startswith(k + '-') or x == k)
    p = P[k][field]
    assert other in p, (k, field, other)
    P[k][field] = re.sub(r'(' + re.escape(other) + r'[^,+ (]*)(\([^)]*\))?', r'\1(?)', p)
# 2 Samuel 17:25 says only "Abigail the daughter of Nahash, sister to Zeruiah":
# not whose husband or wife, nor whether a man or a woman, nor David's parent
def find(k): return next(x for x in P if x.startswith(k))
def without(k, field, other):
    k = find(k)
    assert other in P[k][field], (k, field, other)
    P[k][field] = re.sub(r'[,+]?\s*' + re.escape(other) + r'[^,+ (]*(\([^)]*\))*', '', P[k][field])
for k in list(P):
    if 'Nahash@2Sa.17.25' in P[k]['par'] and not k.startswith('Abigail@2Sa.17.25'): without(k, 'par', 'Nahash@2Sa.17.25')
without('Jesse@Rut.4.17', 'mate', 'Nahash@2Sa.17.25')
P[find('Nahash@2Sa.17.25')].update(type='', desc='Person living at the time of United Monarchy', mate='')
P[find('Nahash@2Sa.17.25')]['kids'] = 'Abigail@2Sa.17.25-1Ch'
# Matthew 1:5: Salmon begat Booz of Rachab. That she's the Rahab of Jericho is
# a reading, for his wife as much as for Boaz's mother
doubt(find('Salmon@Rut'), 'mate', 'Rahab@Jos.2.1')
if 'Salmon@' in P[find('Rahab@Jos')]['mate']: doubt(find('Rahab@Jos'), 'mate', 'Salmon@Rut.4.20')
# A hunt through the text, 29 December 2026:
# Lot's two daughters aren't his wives (Genesis 19:36)
for d in ('daughter1_of_Lot@', 'daughter2_of_Lot@'): without('Lot@Gen.11.27', 'mate', d)
for d in ('daughter1_of_Lot@', 'daughter2_of_Lot@'):
    if 'Lot@Gen' in P[find(d)]['mate']: without(d, 'mate', 'Lot@Gen')
# the four "born to the giant" are the ones 2 Samuel 21:22 counts; Goliath is
# only the brother of one (21:19, 1 Chronicles 20:5)
without('Goliath@1Sa.17.4', 'par', 'Rapha@2Sa')
for k in ('Ishbi-benob@', 'Saph@', 'huge_man@'):
    without('Goliath@1Sa.17.4', 'sib', k); without(k, 'sib', 'Goliath@1Sa')
# Er and Onan died in Canaan (Genesis 46:12)
for k in ('Er@Gen.38', 'Onan@Gen.38'): P[find(k)]['desc'] = 'Man living at the time of the Patriarchs'
# the porter of 1 Chronicles 26:2 is David's
P[find('Zechariah@1Ch.9.21')]['desc'] = P[find('Zechariah@1Ch.9.21')]['desc'].replace('Exile and Return', 'United Monarchy')
# said of no one in the text, though likely enough
doubt(find('Zechariah@2Ch.24.20'), 'par', 'Jehosheba@2Ki.11.2')
doubt(find('Tamar@2Sa.14.27'), 'mate', 'Uriel@2Ch.13.2'); doubt(find('Uriel@2Ch.13.2'), 'mate', 'Tamar@2Sa.14.27')
doubt(find('Maacah@1Ki.15.2'), 'par', 'Tamar@2Sa.14.27') if 'Tamar@2Sa.14.27' in P[find('Maacah@1Ki.15.2')]['par'] else None
for k in ('James@Mat.4.21', 'John@Mat.4.21'):
    if 'Salome@Mat.20.20' in P[find(k)]['par']: doubt(find(k), 'par', 'Salome@Mat.20.20')
doubt(find('Joses@Mat.27.56'), 'par', 'Alphaeus@Mat.10.3')
doubt(find('Ehud@Jdg.3.15'), 'par', 'Gera@Gen.46.21')
# a letter's last verse names only who it names: TIPNR also counted the note
# under it ("written from Philippi... by Titus and Lucas"), which isn't text
ENDS = {'Rom.16.27', '1Co.16.24', '2Co.13.13', '2Co.13.14', 'Gal.6.18', 'Eph.6.24', 'Php.4.23', 'Col.4.18', '1Th.5.28', '2Th.3.18', '1Ti.6.21', '2Ti.4.22', 'Tit.3.15', 'Phm.1.25', 'Heb.13.25'}
STAYS = {'Col.4.18': 'Paul@', '1Co.16.24': 'Jesus@'}

# Jesus' "brethren" (Matthew 13:55): churches differ on whose children they are
for k in ['James', 'Joses', 'Simon', 'Jude']:
    for q in ('Joseph@Mat.1.16', 'Mary@Mat.1.16'):
        k2 = next(x for x in P if x.startswith(k + '@Mat.13.55'))
        if q in P[k2]['par']: doubt(k2, 'par', q)
# TIPNR's slips: Eve listed as Adam's sister too, Deborah's husband as a woman
def entry(k): return next(p for x, p in P.items() if x.startswith(k))
entry('Adam@Gen.2.19')['sib'] = entry('Eve@Gen.3.20')['sib'] = ''
entry('Lappidoth@Jdg.4.4').update(type='Male', desc=entry('Lappidoth@Jdg.4.4')['desc'].replace('Woman', 'Man'))
# Mary's tribe isn't given
next(p for k, p in P.items() if k.startswith('Mary@Mat.1.16'))['tribe'] = '>'

# ---- when ----
# TIPNR puts nearly everyone first named in 1 Chronicles in the divided
# monarchy. Chapters 11 to 29 tell of David's reign: they're his people. The
# lists before them give no time, and neither do we.
DM = 'at the time of Divided Monarchy'
for k, p in P.items():
    m = re.search(r'@1Ch\.(\d+)', k)
    if m and DM in p['desc']:
        p['desc'] = p['desc'].replace(DM, 'at the time of United Monarchy') if int(m[1]) >= 11 else p['desc'].replace(' living ' + DM, '').replace(' ' + DM, '')
# Nahshon stood by Moses in the wilderness (Numbers 1:7)
P[find('Nahshon@Exo')]['desc'] = 'Man living at the time of Egypt and Wilderness'

# ---- the tree ----
# (its places with a founder, "the father of Tekoa", are towns, not people)
pp = {k: p for k, p in P.items() if p['sec'].startswith('PERSON')}
OUT={'wife_of_Heli@Luk.1.5','father_of_Elizabeth@Luk.1.5'}
idre=re.compile(r"([^,+]+@[^,+\s(]+)((?:\([^)]*\))*)")
def ids(s): return [(a.strip(),b) for a,b in idre.findall(s) if a.strip() in pp]
par={};unc=set();uns=set();kids=C.defaultdict(list);adj=C.defaultdict(list);second={}
for k,p in pp.items():
    f=[(a,b) for a,b in ids(p['par']) if '(d)' not in b and a in P]
    if f:
        par[k]=f[0][0]; kids[f[0][0]].append(k)
        if '?' in f[0][1]: unc.add(k)
        if '(a)' in f[0][1]: unc.add(k)
        if len(f)>1:
            second[k]=f[1][0]
            if '?' in f[1][1]: uns.add(k)
    for a,b in ids(p['mate']): adj[k].append((a,'m')); adj[a].append((k,'m'))
for k,p in pp.items():
    for a,b in ids(p['sib']): adj[k].append((a,'s')); adj[a].append((k,'s'))
    for a,b in ids(p['par'])[1:]:
        if '(d' not in b: adj[k].append((a,'p')); adj[a].append((k,'c'))
def root(k):
    s=set()
    while k in par and k not in s: s.add(k);k=par[k]
    return k
for k in list(pp):
    if k in OUT or 'Unnamed#' in k: 
        continue
    while k in par and 'Unnamed#' in par[k]:
        u=par[k]; kids[u].remove(k)
        if u in par: par[k]=par[u]; kids[par[u]].append(k); unc.add(k)
        else: del par[k]
for k in [k for k in pp if k in OUT or 'Unnamed#' in k]:
    if k in par: kids[par[k]].remove(k); del par[k]
    for c in kids[k]: par.pop(c,None)
    del pp[k]; kids.pop(k,None); adj.pop(k,None)
for k in adj: adj[k]=[(a,t) for a,t in adj[k] if a in pp]
second={k:v for k,v in second.items() if v in pp}
adam=next(k for k in pp if k.startswith('Adam@Gen')); J=next(k for k in pp if k.startswith('Jesus@Isa'))
spine=[J]
# Joseph's line, whichever parent the list gives
x=J
while True:
    f=[a for a,b in ids(pp[x]['par']) if '(d' not in b]
    nxt=next((a for a in ([par[x]] if x in par else [])+f if a in pp and root(a)==adam),None)
    if not nxt: break
    spine.append(nxt);x=nxt
S=set(spine)
for i,s in enumerate(spine[:-1]):  # the line runs through this parent
    if par.get(s)!=spine[i+1]:
        if s in par: kids[par[s]].remove(s); second[s]=par[s]
        par[s]=spine[i+1]; kids[spine[i+1]].append(s)
ERA=[('before the Flood',1),('the Patriarchs',2),('Egypt and Wilderness',3),('Conquest',4),("before Israel's Monarchy",4),('United Monarchy',5),('Divided Monarchy',6),('Exile and Return',7),('New Testament',8)]
FIX={}
def era0(k):
    if k in FIX: return FIX[k]
    if k.startswith(('Adam@Gen','Eve@')): return 0   # in Eden
    x=[e for t,e in ERA if t in P[k]['desc']]
    return x[0] if x else None
# nobody lives in a later time than their own child: TIPNR has Ram, seven
# generations before David, in David's time, and all his line stood there.
# (Those who came back from Babylon are sure; their sons came after.)
SURE=('Zerubbabel@','Shealtiel@','Jozadak@')
for _ in range(60):
    moved=0
    for k in pp:
        a=par.get(k)
        if not a or a not in pp or era0(a) is None or era0(k) is None or era0(a)<=era0(k): continue
        if a.startswith(SURE): FIX[k]=era0(a)
        else: FIX[a]=era0(k)
        moved=1
    if not moved: break
print('time put right:',', '.join(f'{k.split("-")[0]} {e}' for k,e in FIX.items()))
sys.setrecursionlimit(20000)
eff={}
def setera(k,e):
    m=era0(k); eff[k]=e if m is None else max(e,m)
    for c in kids[k]: setera(c,eff[k])
setera(adam,0)
W=[0]*9
def chain(k,n):
    W[eff[k]]=max(W[eff[k]],n)
    for c in kids[k]: chain(c,n+1 if eff[c]==eff[k] else 1)
chain(adam,1)
W[8]=max(W[8],6); W[4]=max(W[4],8);W[3]=max(W[3],7);W[0]=6
ST=[sum(W[:i]) for i in range(10)]
COL={}
def down(k,c):
    COL[k]=c
    for x in kids[k]:
        if x not in COL: down(x,max(c+1,ST[eff.get(x,0)]))
down(adam,0)
def assign(rt,a,c):
    # a stands beside someone already placed; those before him go back from there
    path=[a]
    while path[-1]!=rt and path[-1] in par: path.append(par[path[-1]])
    for i,x in enumerate(path): COL[x]=c-i
    def go(x,e):
        m=era0(x); e=max(e,m) if m is not None else e
        for y in kids[x]:
            ey=era0(y); ey=max(e,ey) if ey is not None else e
            if y not in COL: COL[y]=max(COL[x]+1,ST[ey])
            go(y,ey)
    go(rt,era0(rt) or 0)
# No time given: they stand where the text first names them, never before Adam.
# (The owner, 29 December 2026: in the order they appear.) The time each part
# of the Bible is set in, by ERAS in people.rs.
def setting(b,c):
    if b=='Gen': return 0 if c<4 else 1 if c<10 else 2
    if b in('Exo','Lev','Num','Deu'): return 3
    if b in('Jos','Jdg','Rut'): return 4
    if b=='Job': return 2
    if b in('1Sa','2Sa','1Ch','Psa','Pro','Ecc','Sng') or (b=='1Ki' and c<12) or (b=='2Ch' and c<10): return 5
    if b in('Lam','Ezk','Dan','Ezr','Neh','Est','Hag','Zec','Mal'): return 7
    return 6 if BOOKS.index(b)<BOOKS.index('Mat') else 8
def first(k):
    # their entry is named for the first verse that has them: "Ahi@1Ch.5.15"
    m=re.match(r'.*?@([1-3]?[A-Z][a-z]+)\.(\d+)\.(\d+)',k)
    return (BOOKS.index(m[1]),int(m[2]),int(m[3])) if m else (99,0,0)
def named_in(k):
    b,c,_=first(k); return setting(BOOKS[b],c)
def begin(rt):
    # a family's first column: just before the first of them with a time, or
    # else where the text first names one of them
    below=[]; every=[]
    def go(x,n):
        every.append(x)
        if era0(x) is not None: below.append(ST[era0(x)]-n)
        for y in kids[x]: go(y,n+1)
    go(rt,0)
    if below: return max(1,min(below)),True
    return ST[named_in(min(every,key=first))],False
done=set()
def merge(A,B,sh):
    na,ca=A;nb,cb=B
    for k,y in nb.items(): na[k]=y+sh
    for d,(l,h) in cb.items():
        l+=sh;h+=sh
        ca[d]=(min(ca[d][0],l),max(ca[d][1],h)) if d in ca else (l,h)
def shifts(A,B):
    # how far B must go down, or up, to clear A at every depth they share
    ca,cb=A[1],B[1]; com=[d for d in cb if d in ca]
    if not com: return 0,0
    return max(ca[d][1]-cb[d][0] for d in com)+1, min(ca[d][0]-cb[d][1] for d in com)-1
def beside(A,B,y,want):
    # B's point y as near to want as it goes, above or below
    dn,up=shifts(A,B)
    if want-y>=dn: sh=want-y
    elif want-y<=up: sh=want-y
    else: sh=dn if abs(dn+y-want)<=abs(up+y-want) else up
    merge(A,B,sh)
def rel(k,d):
    out=[]
    for a,t in adj[k]:
        r=root(a)
        if a in done or r in done or r==adam: continue
        if a not in COL: assign(r,a,d+(1 if t=='c' else -1 if t=='p' else 0))
        out.append((a,build(r,COL[r])))
    return out
def build(k,d):
    done.add(k)
    cs=[c for c in kids[k] if c not in done]
    d=COL[k]
    blocks=[]
    for c in cs:
        B=build(c,COL[c]); y=B[0][c]
        for q in range(d+1,COL[c]):   # its line runs along here
            l,h=B[1].get(q,(y,y)); B[1][q]=(min(l,y),max(h,y))
        blocks.append((c,B))
    A=({},{});y=0
    sp=[x for x in blocks if x[0] in S]; o=[x for x in blocks if x[0] not in S]
    if sp:
        c,B=sp[0]; merge(A,B,-B[0][c]); 
        for c,B in sorted(o,key=lambda x:len(x[1][0])): beside(A,B,B[0][c],0)
    elif o:
        for c,B in o:
            dn,_=shifts(A,B) if A[1] else (0,0)
            merge(A,B,dn)
        y=(A[0][o[0][0]]+A[0][o[-1][0]])/2
    K0=({k:0},{d:(0,0)})
    if k in S or not A[1]: merge(A,K0,y)
    else:
        beside(A,K0,0,y); y=A[0][k]
    if k in S and k in par: A[1][d-1]=(min(0,A[1].get(d-1,(0,0))[0]),max(0,A[1].get(d-1,(0,0))[1]))
    for a,B in rel(k,d): beside(A,B,B[0][a],y)
    dep.update({n:None for n in ()})
    D[k]=d
    return A
D={};dep={}
N0,_c=build(adam,0)
mn=min(N0.values())
pos={k:(D[k],y-mn) for k,y in N0.items()}
row=[int(max(N0.values())-mn)+1]
for k in second:
    if second[k].startswith('Nahash@'): uns.add(k)
LK=[k for k in P if k.startswith('LORD@')][0]
SP=[k for k in P if k.startswith(('Gabriel@','Seraph@','Abaddon@','Satan@','Legion@','Lucifer@','Azazel@'))]
MI=next(k for k in pp if k.startswith('Michael@Dan'))
top=min(y for d,y in pos.values() if d<=6)
pos[LK]=(-9,pos[adam][1]); par[adam]=LK
order=[x for n in('Gabriel','Michael','Seraph','Abaddon','Azazel','Lucifer','Satan','Legion') for x in SP+[MI] if x.startswith(n+'@')]
for i,k in enumerate(order): pos[k]=(-7,pos[adam][1]-14-(len(order)-1-i)*6); par[k]=LK
# who or what these are, churches read in different ways
for k in order:
    if k.startswith(('Azazel@', 'Lucifer@')): unc.add(k)
# everyone whose line isn't given: small families first, then one by one
main=len(pos); fam=[];one=[]
for k in sorted(pp,key=str.lower):
    if k in pos or k in done: continue
    rt=root(k)
    if rt in done or rt in pos: rt=k
    e=era0(rt)
    if rt not in COL: assign(rt,rt,begin(rt)[0] if e is None else ST[e])
    N=build(rt,COL[rt]); (fam if len(N[0])>1 else one).append(N)
def zone(e): return ST[e],ST[e+1]
bot=max(y for d,y in pos.values()); lay={}; LAYER={}
def pack(items,y0,L):
    sky=C.defaultdict(lambda:y0); 
    for nodes,cont in items:
        lo=min(cont);hi=max(cont); m=min(nodes.values())
        best=None
        k0=min(nodes,key=lambda q:D[q]); w=hi-lo+1
        if era0(k0) is not None: za,zb=zone(era0(k0))
        elif any(era0(q) is not None for q in nodes): za,zb=lo,lo+1   # by the ones with a time
        else: za,zb=zone(named_in(min(nodes,key=first)))
        for x in range(za,max(za+1,zb-w+1)):
            y=max(sky[x+c-lo]-(cont[c][0]-m) for c in cont)
            if best is None or y<best[0]: best=(y,x)
        y,x=best
        for q,v in nodes.items(): pos[q]=(x+D[q]-lo,y+v-m); LAYER[q]=L
        for c in cont: sky[x+c-lo]=y+cont[c][1]-m+(2 if len(nodes)>1 else 1)
    return max(sky.values())
def in_order(them,y0,L):
    # one by one: in their time, across it in the order the text names them
    by=C.defaultdict(list)
    for k,e in them: by[e].append(k)
    low=y0
    for e,l in by.items():
        l.sort(key=lambda k:(first(k),k.lower())); za,zb=zone(e); at=C.Counter()
        for i,k in enumerate(l):
            x=za+i*(zb-za)//len(l); pos[k]=(x,y0+at[x]); LAYER[k]=L; at[x]+=1; low=max(low,y0+at[x])
    return low
fam.sort(key=lambda b:-len(b[0]))
y1=bot+8; e1=pack(fam,y1,1)
y2=e1+7; e2=in_order([(k,named_in(k) if era0(k) is None else era0(k)) for n,_ in one for k in n],y2,2)
GD=sorted([k for k,p in P.items() if p['type']=='Supernatural' and 'deit' in p['desc'] and k not in order and k!=LK],key=str.lower)
ERAX={k:named_in(k) for k in GD}
y3=e2+7; e3=in_order(list(ERAX.items()),y3,3)

# Mary as Heli's daughter is a reading of Luke 3:23, not the text
unc |= {k for k in pos if k.startswith('Mary@Mat.1.16')}
# Jesus was "as was supposed" the son of Joseph (Luke 3:23): dotted too
unc.add(J)

# Eve beside Adam
eve = next(k for k in pos if k.startswith('Eve@Gen'))
pos[eve] = (pos[adam][0], pos[adam][1] + 1)

# and a wife of the line beside her husband there, not off with her first
# husband's family: Ruth by Boaz
for k in spine:
    for w in dict.fromkeys(w for w, t in adj[k] if t == 'm'):
        if w in par or w not in pos or w in S or abs(pos[w][1] - pos[k][1]) < 30: continue
        y = pos[k][1] + 1
        while any(d == pos[k][0] and abs(q - y) < .9 for d, q in pos.values()): y += 1
        print('beside', k.split('@')[0], ':', w, pos[w], '->', y)
        pos[w] = (pos[k][0], y)

pos_used = set()
for k, (d, y) in sorted(pos.items(), key=lambda t: t[0] not in S):
    while (d, round(y, 2)) in pos_used: y += .5
    pos_used.add((d, round(y, 2))); pos[k] = (d, y)

# ---- write ----
DEMONS = ('Lucifer@', 'Satan@', 'Legion@')
def kind(k):
    if k == LK: return 'G'
    if k in order: return 'd' if k.startswith(DEMONS) else 'a'
    return 'o' if k in GD else 'p'
def name(k):
    n = k.split('@')[0]
    n = {'LORD': 'God', 'Seraph': 'Seraphim'}.get(n, n)
    if k.startswith('Israel@Gen.25'): return 'Jacob'  # TIPNR files him under Israel; Genesis names him Jacob
    if '_' in n:
        n = re.sub(r'(\w)([12])_of', r'\1_of', n).replace('_', ' ')
        n = re.sub(r'^a ', '', n).replace('motherInLaw', 'mother-in-law')
        n = n[0].upper() + n[1:]
    return n
def also(k):
    mine = name(k)
    more = [n for n, _ in P[k]['names'].most_common()] + [n.strip() for n, _ in P[k]['kjv'].most_common() if not re.search(r'(ite|ites|itish|ish)$', n)]
    return ', '.join(n for n in dict.fromkeys([k.split('@')[0], *more]) if n != mine and n not in ('God', 'LORD', 'Lord') and re.match(r"^[A-Z][A-Za-z'’\- ]+$", n))
def role(p):
    if p['sec'].startswith('PLACE') or p['desc'].startswith('Word'): return ''
    r = re.split(r'(?: of)? living| at the time| in the (?:Old|New) Test| of the time| in the time', p['desc'])[0].strip(' ,')
    if r == 'Person': return ''
    r = re.sub(r' (?:from or )?of$', '', r).replace('Barnabus', 'Barnabas')
    return re.sub(r'\s*\(\?\)$', '', r) if 0 < len(r) < 48 and '@' not in r else ''
def refs_of_god(folder):
    # TIPNR stops at "Gen.2.4; etc." for God: his verses are the ones whose words
    # STEPBible's tagged text marks as him (TAHOT: "»LORD@Gen.1.1"; TAGNT: theos
    # as a title, "N-GSM-T", not "a god" or "gods"). "Lord" in the New Testament
    # is left out: the tags don't say whether God or Jesus is meant.
    o = set()
    for f in sorted(os.listdir(folder)):
        if not f.startswith(('TAHOT', 'TAGNT')): continue
        greek = f.startswith('TAGNT')
        for line in open(os.path.join(folder, f), encoding='utf-8'):
            m = re.match(r'([1-3]?[A-Z][a-z]+)\.(\d+)\.(\d+)', line)
            if m and m[1] in STEP and (re.search(r'\tG2316=N-[NGDAV]SM-T\b', line) if greek else '»LORD@Gen.1.1' in line):
                o.add((BOOKS.index(m[1]), int(m[2]), max(1, int(m[3]))))
    return ' '.join(f'{STEP[BOOKS[b]]}.{c}.{v}' for b, c, v in sorted(o))
def refs(k):
    o = []; b = c = None
    for part in re.split(r'[;,]\s*', P[k]['all']):
        if part.startswith('LXX'): continue  # in the Greek Old Testament only
        m = re.match(r'(?:([1-3]?[A-Z][a-z]+)\.)?(?:(\d+)\.)?(\d+)', re.sub(r'\(.*?\)', '', part).strip())
        if not m: continue
        b, c = m[1] or b, m[2] or c
        # (a psalm's title is verse 0 there)
        if f'{b}.{c}.{m[3]}' in ENDS and not k.startswith(('Jesus@', 'LORD@', STAYS.get(f'{b}.{c}.{m[3]}', 'Jesus@'))): continue
        if b in STEP and c: o.append((BOOKS.index(b), int(c), max(1, int(m[3]))))
    return ' '.join(f'{STEP[BOOKS[b]]}.{c}.{v}' for b, c, v in sorted(set(o)))
ks = sorted((k for k in pos if k == LK or refs(k)), key=lambda k: (name(k).lower(), BOOKS.index(k.split('@')[1][:3]) if k.split('@')[1][:3] in BOOKS else 99, k))
ix = {k: i for i, k in enumerate(ks)}
def many(s, k):
    out = []
    for a, b in ids(s):
        if a in ix and a != k and '(d)' not in b: out.append(f"{ix[a]}{'a' if '(a)' in b else ''}{'?' if '?' in b else ''}")
    return ' '.join(dict.fromkeys(out))
rows = []
for k in ks:
    p = P[k]; d, y = pos[k]
    e = None if kind(k) in 'adG' else era0(k) if k in pp else ERAX.get(k)
    flags = (1 if k in S else 0) | (2 if k in unc else 0) | (4 if k in uns else 0)
    tribe = p['tribe'].strip()
    tribe = '' if tribe.startswith('>') or kind(k) != 'p' or tribe == 'Early Patriarch' else re.sub(r'\?? \(in.*', '', tribe)
    fam = kind(k) == 'p'
    r = refs_of_god(sys.argv[3]) if k == LK else refs(k)
    rows.append([re.sub(r'-\w*$', '', k), name(k), also(k), kind(k), {'Male': 'm', 'Female': 'f', 'Group': 'g'}.get(p['type'], ''), role(p) if fam else '',
        '' if e is None else str(e), tribe, many(p['par'], k) if fam else '', many(p['mate'], k) if fam else '', many(p['sib'], k) if fam else '',
        str(d), f'{y:g}' if y == int(y) else f'{y:.1f}', str(ix.get(par.get(k), '')), str(ix.get(second.get(k), '')), str(flags), str(LAYER.get(k, 0)), r])
assert len({r[0] for r in rows}) == len(rows), 'two people with one id'
with open(sys.argv[2], 'wb') as h, gzip.GzipFile(filename='', mode='wb', fileobj=h, mtime=0) as g:
    g.write(('\t'.join(['#', *map(str, ST), *map(str, W)]) + '\n').encode())
    g.write('\n'.join('\t'.join(r) for r in rows).encode() + b'\n')
print(len(rows), 'characters;', C.Counter(r[3] for r in rows), '; without verses:', [r[1] for r in rows if not r[-1]][:20], '; layers', C.Counter(r[16] for r in rows))
