# What Easton's Bible Dictionary (M. G. Easton, third edition, 1897, public
# domain) says about the people the Bible names, in its own words.
#   python3 tools/mkeaston.py eastons.jsonl crates/bible-core/data/people.tsv.gz crates/bible-core/data/easton.tsv.gz
#
# eastons.jsonl is the dictionary's text, one entry a line, from
# huggingface.co/datasets/JWBickel/BibleDictionaries (a copy is in
# github.com/garydavenport73/eastons-bible-dictionary-json; that repository's
# own eastons.json was sorted by an AI, and isn't used).
#
# Easton numbers his entries where people share a name: "(1.) The son of Obed".
# Whose each is goes by the verses it cites, never by the name alone, and only
# by verses that name one of them and no other of the name. One that cites
# another's too, or none, is left out: better nothing than the wrong Mary.
# Jesus, angels and demons are left out as well: what those are, churches read
# in different ways, and this is one man's reading.
# One line each: id, paragraphs.
import collections as C, gzip, json, re, sys
BOOKS = {'Gen': 'Gen', 'Ex': 'Exod', 'Lev': 'Lev', 'Num': 'Num', 'Deut': 'Deut', 'Josh': 'Josh', 'Judg': 'Judg', 'Ruth': 'Ruth',
 '1 Sam': '1Sam', '2 Sam': '2Sam', '1 Kings': '1Kgs', '2 Kings': '2Kgs', '1 Chr': '1Chr', '2 Chr': '2Chr', 'Ezra': 'Ezra', 'Neh': 'Neh',
 'Esther': 'Esth', 'Job': 'Job', 'Ps': 'Ps', 'Prov': 'Prov', 'Eccl': 'Eccl', 'Cant': 'Song', 'Isa': 'Isa', 'Jer': 'Jer', 'Lam': 'Lam', 'Ezek': 'Ezek',
 'Dan': 'Dan', 'Hos': 'Hos', 'Joel': 'Joel', 'Amos': 'Amos', 'Obad': 'Obad', 'Jonah': 'Jonah', 'Micah': 'Mic', 'Nah': 'Nah', 'Hab': 'Hab', 'Zeph': 'Zeph',
 'Hag': 'Hag', 'Zech': 'Zech', 'Mal': 'Mal', 'Matt': 'Matt', 'Mark': 'Mark', 'Luke': 'Luke', 'John': 'John', 'Acts': 'Acts', 'Rom': 'Rom',
 '1 Cor': '1Cor', '2 Cor': '2Cor', 'Gal': 'Gal', 'Eph': 'Eph', 'Phil': 'Phil', 'Col': 'Col', '1 Thess': '1Thess', '2 Thess': '2Thess',
 '1 Tim': '1Tim', '2 Tim': '2Tim', 'Titus': 'Titus', 'Philemon': 'Phlm', 'Heb': 'Heb', 'James': 'Jas', '1 Pet': '1Pet', '2 Pet': '2Pet',
 '1 John': '1John', '2 John': '2John', '3 John': '3John', 'Jude': 'Jude', 'Rev': 'Rev', 'Song of Sol': 'Song', 'Esth': 'Esth', 'Mic': 'Mic', 'Exod': 'Exod', 'Philem': 'Phlm'}
CITE = re.compile(r'\b(' + '|'.join(sorted(map(re.escape, BOOKS), key=len, reverse=True)) + r')\.? (\d+:[\d:;, \-]*\d)|(?<=[(;,] )(\d+:\d+(?:-\d+)?)')
def cites(text):
    out = set(); book = None
    for m in CITE.finditer(text):
        if m[1]: book = BOOKS[m[1]]
        if not book: continue
        c = None
        for part in re.split(r'[;,] ?', m[2] or m[3]):
            p = re.match(r'(?:(\d+):)?(\d+)(?:-(\d+))?$', part.strip())
            if not p: continue
            c = p[1] or c
            if c is None: continue
            for v in range(int(p[2]), min(int(p[3] or p[2]), int(p[2]) + 60) + 1): out.add(f'{book}.{c}.{v}')
    return out
people = []
for l in gzip.open(sys.argv[2], 'rt', encoding='utf8'):
    f = l.rstrip('\n').split('\t')
    if f[0] != '#' and f[3] == 'p' and not f[0].startswith('Jesus@Isa'): people.append((f[0], f[1], f[2].split(', '), set(f[17].split())))
names = C.defaultdict(list)
for i, p in enumerate(people):
    for n in {p[1], *p[2], p[1].split(' ')[0]}:
        if n: names[n.lower()].append(i)
said = C.defaultdict(list); lost = 0
for l in open(sys.argv[1], encoding='utf8'):
    if not l.strip(): continue
    e = json.loads(l); who = names.get(e['term'].strip().lower())
    if not who: continue
    parts = [re.sub(r'\[\d+\]', '', ' '.join(d.split())) for d in e['definitions'] if d.strip()]
    # the numbered entries, wherever in a paragraph they start: "...the wives
    # of Esau. (2.) The father of the prophet Hosea" is two men
    parts = [x for d in parts for x in re.split(r'(?<=[.;,)"”\]:]) +(?=\(\d+\.\))', d) if x.strip()]
    senses = [[]]
    for d in parts:
        if re.match(r'(?:[^().]{0,60}\. )?\(\d+\.\)', d) and senses[-1]: senses.append([])
        senses[-1].append(d)
    for s in senses:
        text = ' '.join(s); c = cites(text)
        # one that still has numbers in it runs several together
        if len(re.findall(r'\(\d+\.\)', text)) > 1: lost += 1; continue
        # the verses only one of them has
        own = C.Counter(h[0] for h in ([i for i in who if v in people[i][3]] for v in c) if len(h) == 1)
        if not own or len(own) > 1: lost += 1; continue
        i = next(iter(own))
        said[i].append((e['term'].strip().lower() == people[i][1].lower(), own[i], s))
# Wrong against the text, or about another of the name (a hunt through them,
# 29 December 2026): Nahash "father of Amasa" (2 Samuel 17:25 says Ithra),
# Hanun of Moab (Ammon, 10:1), Hepher son of Asher (Ashur, 1 Chronicles 4:5),
# Amnon son of Shammai (Shimon, 4:20), Shecaniah a priest (David's line,
# 3:21), Jehoiachin son of "Jehoiakin", Gaius the Macedonian (Acts 19:29)
# given to the one in Corinth, Ephah and the measure of that name
WRONG = {'Nahash@2Sa.17.25', 'Hanun@2Sa.10.1', 'Hepher@1Ch.4.6', 'Amnon@1Ch.4.20', 'Shecaniah@1Ch.3.21', 'Jehoiachin@2Ki.24.6', 'Gaius@Rom.16.23', 'Ephah@1Ch.2.47'}
def says_something(t):
    bare = re.sub(r'\([^)]*\)', '', t); bare = CITE.sub('', bare)
    return len(re.findall(r'[a-z]{2,}', bare)) >= 4 and not re.match(r'(Another|The chief of these|\W*\d)', bare.strip())
rows = []
for i, all_ in said.items():
    s = max(all_, key=lambda t: t[:2])[2]
    # "Jehovah is he. (4.) King of Israel": the number means nothing alone
    s = [re.sub(r'^((?:[^().]{0,60}\. )?)\(\d+\.\) ?', r'\1', s[0])] + s[1:]
    # these open with something else of the name (casting lots; Egypt called
    # Rahab), or with what was before them
    if people[i][0].split('@')[0] in ('Moses', 'Lot', 'Jude', 'Queen_of_Sheba', 'Rahab'):
        s = s[next((n for n, d in enumerate(s) if cites(d) & people[i][3]), 0):]
    if people[i][0] in WRONG or not says_something(s[0]): lost += 1; continue
    rows.append('\t'.join([people[i][0], *s]))
rows.sort()
with open(sys.argv[3], 'wb') as h, gzip.GzipFile(filename='', mode='wb', fileobj=h, mtime=0) as g: g.write(('\n'.join(rows) + '\n').encode())
print(len(rows), 'people;', lost, 'entries left out')
