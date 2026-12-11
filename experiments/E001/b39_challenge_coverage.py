#!/usr/bin/env python3
"""B39f.3q: offline local depth<=2 challenge coverage.
No VM execution or world resource accounting; not a blind evaluation.
Finite signatures are not a proof of equivalence outside the probe domain.
"""
from itertools import product

OBSERVED = [(0, 0), (0,), (1, 0), (0, 0, 1, 0), (3, 0)]
ALPHABET = (0, 1, 2, 3, 5, 7, 15, 31, 127, 128, 255)
NARROW = [(0, k) for k in range(1, 256)]
BROAD = list(dict.fromkeys(NARROW + [
    x for n in range(1, 4) for x in product(ALPHABET, repeat=n)
]))
BROAD = [x for x in BROAD if x not in OBSERVED]
EDITS = [()] + [(a,) for a in range(8)] + list(product(range(8), repeat=2))

def features(x):
    fold = 0
    for v in x:
        fold ^= v
    return len(x), fold, x[0], x[-1]

def value(j, edits, x):
    f = features(x)
    a, b, op, depth = j % 3, j // 3 % 3, j // 9 % 2, j // 18
    y = (f[a] ^ f[b] if op else f[a] + f[b]) + depth * f[0]
    for k in edits:
        y = y + f[k] if k < 4 else y ^ f[k % 4]
    return y

def audit(j):
    live = [e for e in EDITS if all(value(j, e, x) == value(j, (), x)
                                    for x in OBSERVED)]
    old = tuple(value(j, (), x) for x in BROAD)
    signatures = {}
    for e in live:
        signature = tuple(value(j, e, x) for x in BROAD)
        if signature != old:
            signatures.setdefault(signature, e)
    alternatives = list(signatures.values())
    def remaining(es, q):
        y = value(j, (), q)
        return [e for e in es if value(j, e, q) == y]
    def greedy(pool):
        es, chosen = alternatives[:], []
        while es:
            q = min(pool, key=lambda x: len(remaining(es, x)))
            new = remaining(es, q)
            if len(new) == len(es):
                break
            chosen.append((q, len(new)))
            es = new
        return chosen, es
    r3 = remaining(alternatives, (0, 3))
    r5 = remaining(alternatives, (0, 5))
    both = remaining(r3, (0, 5))
    print(dict(ordinal=j, descriptors=len(live), signatures=len(alternatives),
               after3=len(r3), after5=len(r5), after_both=len(both),
               remaining_edits=both, narrow=greedy(NARROW),
               broad=greedy(BROAD)))

if __name__ == "__main__":
    for ordinal in (1, 10, 19, 28):
        audit(ordinal)
