use super::*;

#[derive(Clone, Copy)]
struct Decision {
    value: f64,
    id: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Before,
    After,
}

struct Node {
    phase: Phase,
    next: [usize; 2],
}

fn choose(
    nodes: &mut Vec<Node>,
    phase: Phase,
    p: f64,
    fee: f64,
    stop: Decision,
    children: [Decision; 2],
) -> Decision {
    let same = 2. / 3. - p / 6.;
    let value = (1. - same) * children[0].value + same * children[1].value - fee;
    if value <= stop.value {
        return stop;
    }
    nodes.push(Node {
        phase,
        next: children.map(|d| d.id),
    });
    Decision {
        value,
        id: nodes.len() + 1,
    }
}

fn allocate(fee: f64) -> (Decision, Vec<Node>) {
    let empty = Decision { value: 0., id: 0 };
    let mut pre = [[empty; 17]; 17];
    let mut nodes = Vec::new();
    for n in (0..=16).rev() {
        for k in 0..=n {
            let old = 1. / (1. + 2f64.powi(k as i32) * (2f64 / 3.).powi(n as i32));
            let prior = old + (1. - 2. * old) * 0.05;
            let cap = (16 - n).min(4);
            let mut post = [[empty; 5]; 5];
            for i in (0..=cap).rev() {
                for j in 0..=i {
                    let p = prior
                        / (prior + (1. - prior) * 2f64.powi(j as i32) * (2f64 / 3.).powi(i as i32));
                    let v = 117500. * (1. - p) - 77120000. / 90. * p;
                    let stop = Decision {
                        value: v.max(0.),
                        id: usize::from(v > 0.),
                    };
                    post[i][j] = if i == cap {
                        stop
                    } else {
                        choose(
                            &mut nodes,
                            Phase::After,
                            p,
                            fee,
                            stop,
                            [post[i + 1][j], post[i + 1][j + 1]],
                        )
                    };
                }
            }
            let wait = post[0][0];
            pre[n][k] = if n == 16 {
                wait
            } else {
                choose(
                    &mut nodes,
                    Phase::Before,
                    old,
                    fee,
                    wait,
                    [pre[n + 1][k], pre[n + 1][k + 1]],
                )
            };
        }
    }
    (pre[0][0], nodes)
}

struct Schedule {
    table: Vec<u8>,
    phases: Vec<Phase>,
}
impl Schedule {
    fn encode(&mut self, nodes: &[Node], id: usize) -> u8 {
        if id < 2 {
            return id as u8;
        }
        let node = &nodes[id - 2];
        let [diff, same] = node.next.map(|child| self.encode(nodes, child));
        for (i, &phase) in self.phases.iter().enumerate() {
            let at = 2 + 5 * i;
            if phase == node.phase && self.table[at..at + 2] == [same, diff] {
                return at as u8;
            }
        }
        let code = self.table.len();
        self.table.extend([same, diff, same, diff, same]);
        self.phases.push(node.phase);
        assert!(self.table.len() <= 257);
        code as u8
    }
}

fn measure(fee: i64, full: bool) -> i64 {
    let (initial, nodes) = allocate(fee as f64);
    let mut schedule = Schedule {
        table: vec![0, 1],
        phases: vec![],
    };
    let start = schedule.encode(&nodes, initial.id);
    let roots = [
        compact_sampler(None),
        compact_sampler(Some(&schedule.table)),
    ];
    let ps = roots
        .each_ref()
        .map(|r| [8, 120].map(|x| isolated(r.clone(), x)));
    for id in (2..schedule.table.len()).step_by(5) {
        for mask in 0..16usize {
            let mut state = id as u8;
            for i in 0..4 {
                state = transition(&ps[usize::from(i == 3)], state, (mask >> i) & 1);
            }
            assert_eq!(state, schedule.table[id + (mask.count_ones() as usize) % 2]);
        }
    }
    let mut cost = None;
    for scenario in 0..if full { 3 } else { 1 } {
        let (mut state, mut id) = (start, initial.id);
        let (mut before, mut after) = (0, 0);
        while state >= 2 {
            let phase = schedule.phases[(usize::from(state) - 2) / 5];
            let node = &nodes[id - 2];
            assert!(phase == node.phase);
            let same = if phase == Phase::Before {
                assert_eq!(after, 0);
                before += 1;
                scenario != 1
            } else {
                after += 1;
                scenario == 2
            };
            assert!(before + after <= 16 && after <= 4);
            let mut paid = 0;
            for (i, x) in [0, usize::from(same), 0, 1].into_iter().enumerate() {
                let slot = usize::from(i == 3);
                let (out, delta) = charge(roots[slot].clone(), state, x);
                assert_eq!(out, transition(&ps[slot], state, x));
                paid += delta;
                state = out;
            }
            assert_eq!(*cost.get_or_insert(paid), paid);
            id = node.next[usize::from(same)];
            if !full {
                break;
            }
        }
        if full {
            assert_eq!(id, state as usize);
            assert_eq!(state, u8::from(scenario == 2));
            assert_eq!(after > 0, scenario != 1);
        }
        println!("ALLOC fee={fee} real={} nodes={} value={} scenario={scenario} before={before} after={after} state={state}",cost.unwrap(),schedule.phases.len(),initial.value);
    }
    cost.unwrap()
}

#[test]
fn allocation_price() {
    assert!((allocate(204.).0.value - 1416.81780064).abs() < 1e-6);
    let mut fee = 204;
    for _ in 0..5 {
        let actual = measure(fee, false);
        if fee == actual {
            return;
        }
        fee = actual;
    }
    panic!("no self-consistent price");
}

#[test]
fn allocation_native() {
    assert!((allocate(235.).0.value - 1199.08689634131).abs() < 1e-6);
    assert_eq!(measure(235, true), 235);
}
