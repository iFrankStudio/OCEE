# B39e.8 supplementary reference diagnostic: strong static baseline
# Independent of pending native CI; not a VM action or experiment acceptance.
from itertools import combinations, permutations

REPS = (0,1,2,4,5,8,9,10,11,14,18,19,20,22,23,26,27,28,29,32,36,37,38,40,41,44,46,47,50)
PROBES = tuple((k//2,0) if k%2==0 else (0,(k+1)//2) for k in range(8))

def value(j, x):
    xor = 0
    for byte in x:
        xor ^= byte
    f = (len(x),xor,x[0])
    a,b = f[j%3],f[(j//3)%3]
    return (a^b if (j//9)%2 else a+b)+(j//18)*len(x)

pairs = tuple(combinations(REPS,2))
masks = {pair:sum(1<<i for i,q in enumerate(PROBES)
                  if value(pair[0],q)!=value(pair[1],q)) for pair in pairs}
assert len(pairs)==406 and all(masks.values())
unresolved = [sum((h&m)==0 for h in masks.values()) for m in range(256)]

def cost(order):
    m=0
    total=0
    for i in order:
        total+=unresolved[m]
        m|=1<<i
    return total

rotations=[tuple((i+k)%8 for k in range(8)) for i in range(8)]
rot_costs=[cost(order) for order in rotations]
assert rot_costs==[537,459,459,512,487,441,435,536]
best=min((cost(order),order) for order in permutations(range(8)))
assert best==(434,(6,1,0,2,3,4,5,7))
assert unresolved[1<<6]==28 and unresolved[(1<<6)|(1<<1)]==0

fixture=((2,47),(1,10),(2,11))
def fixture_cost(order):
    return [next(k+1 for k,i in enumerate(order) if masks[p]&(1<<i))
            for p in fixture]
assert fixture_cost(rotations[0])==[1,4,5]
assert fixture_cost(best[1])==[2,1,1]
print("pairs",len(pairs),"probes",PROBES)
print("rotation costs",rot_costs)
print("best static total/order",best)
print("fixture original/best",fixture_cost(rotations[0]),fixture_cost(best[1]))
