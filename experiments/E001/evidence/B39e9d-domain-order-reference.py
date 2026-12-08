"""B39e.9d supplemental reference, not native CI or a blind study.
Distinct ordered triples of length-one/two inputs over bytes 0..5,
canonical target representatives, only cases reaching residual generation.
No reference statistics are fed to the VM.
"""
from collections import Counter, defaultdict
from itertools import product, permutations

REPS = (0,1,2,4,5,8,9,10,11,14,18,19,20,22,23,26,27,28,29,32,36,37,38,40,41,44,46,47,50)
INPUTS = tuple(q for n in (1,2) for q in product(range(6), repeat=n))
def value(j, x):
    folded = 0
    for byte in x:
        folded ^= byte
    f = (len(x), folded, x[0])
    a,b = f[j%3], f[(j//3)%3]
    return (a^b if (j//9)%2 else a+b)+(j//18)*len(x)
def bucket(c, q):
    return max(Counter(value(j,q) for j in c).values())
def flip(q,k):
    return tuple(b^1 if i==k else b for i,b in enumerate(q))

values = {q: {j:value(j,q) for j in REPS} for q in INPUTS}
by = Counter()
keys = [defaultdict(Counter),defaultdict(Counter)]
pairsets = [defaultdict(set),defaultdict(set)]
pairs = set()
for x,y,z in permutations(INPUTS,3):
    groups = defaultdict(list)
    for j in REPS:
        groups[values[x][j],values[y][j],values[z][j]].append(j)
    for c in groups.values():
        if len(c)!=4:
            continue
        alt=flip(x,0)
        probes=(x+y,x+z,alt)
        q=min(probes,key=lambda p:bucket(c,p))
        if bucket(c,q)!=2:
            continue
        tail=flip(q,len(q)-1)
        for target in c:
            out=value(target,q)
            r=tuple(j for j in c if value(j,q)==out)
            if len(r)!=2 or bucket(r,alt)!=2 or bucket(r,tail)!=2:
                continue
            scores=(bucket(r,(3,0)),bucket(r,(0,1)))
            assert scores!=(2,2)
            by[scores]+=1
            pairs.add(r)
            for i,k in enumerate((q,(q,out))):
                keys[i][k][scores]+=1
                pairsets[i][k].add(r)
def summarize(i):
    conflicts=[k for k,c in keys[i].items() if c[1,2] and c[2,1]]
    return (len(keys[i]),len(conflicts),sum(sum(keys[i][k].values()) for k in conflicts),
            sum(len(p)>1 for p in pairsets[i].values()))
assert len(INPUTS)==42
assert by==Counter({(1,2):2406,(2,1):84})
assert len(pairs)==16
assert summarize(0)==(54,2,24,25)
assert summarize(1)==(110,0,0,5)
print("eligible target/triple cases",sum(by.values()),"by score",by,"residual pairs",len(pairs))
print("input key",summarize(0),"fourth-evidence key",summarize(1))
print("static generation calls",2406+2*84,"clairvoyant lower bound",2490)
