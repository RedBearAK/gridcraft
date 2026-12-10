import sys, re, collections
# usage: classify.py head.tsv[,more] main.tsv[,more]
def load(paths):
    d = {}
    for p in paths.split(','):
        for line in open(p):
            f = line.rstrip('\n').split('\t')
            key = (f[0], f[1])
            runs = {}
            for part in f[2:]:
                if part.startswith('threads'):
                    name, steps = part.split(':', 1)
                    runs[name] = [re.match(r'(\d+)/(\d+)(\w*)', s).groups() for s in steps.split()]
            m = re.search(r'exempt (\d+) later (\d+)', f[-1])
            d[key] = (runs, m.groups() if m else None)
    return d
head = load(sys.argv[1]); main = load(sys.argv[2]) if len(sys.argv) > 2 else {}
classes = collections.Counter(); examples = collections.defaultdict(list)
for key, (runs, cnt) in head.items():
    mruns = main.get(key, ({}, None))[0].get('threads1')
    for th, steps in runs.items():
        for i, (r, dcount, flags) in enumerate(steps):
            r, dcount = int(r), int(dcount)
            limit = r >= 8
            if dcount == 0 and not limit and 'x' not in flags and 'c' not in flags:
                continue
            if mruns is None:
                mlabel = 'main?'
            else:
                mr, md, mf = mruns[i]
                mlabel = 'main-differs' if int(md) > 0 else ('main-limit' if int(mr) >= 8 else 'main-matches')
            kind = ('value' if dcount else 'novalue') + ('+limit' if limit else '') + ('+cross' if 'x' in flags else '') + ('+circ' if 'c' in flags else '')
            c = (th, kind, mlabel)
            classes[c] += 1
            if len(examples[c]) < 6:
                examples[c].append(f'{key[0]} [{key[1]}] step{i} rounds {r} diffs {dcount}' + (f' main {mruns[i]}' if mruns else ''))
for c, n in sorted(classes.items()):
    print(n, c)
    for e in examples[c]:
        print('    ', e)
