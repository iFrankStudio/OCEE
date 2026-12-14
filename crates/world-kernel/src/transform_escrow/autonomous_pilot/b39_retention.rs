use super::*;

#[test]
fn retention_io() {
    let (schedule, _, tags, actions) = terminal_table();
    let base = tags
        .iter()
        .position(|&id| usize::from(id) == schedule.table.len())
        .unwrap();
    let (tag, _) = charge(compact_sampler(Some(&tags)), base as u8, 0);
    assert_eq!(tag as usize, schedule.table.len());
    assert_eq!(actions[0], schedule.table[base]);
    for fee in [8, 120] {
        let policy = Policy::Calibrate;
        let values = orders(4);
        let raw = paid_batch(policy, 64, fee, &values, 120);
        for len in [1, 16, 64] {
            let input = vec![tag; len];
            let (read, next) = execute_batch(
                policy,
                64,
                fee,
                &values,
                120,
                compact_sampler(None),
                Some(&input),
            );
            assert_eq!(next, [tag + u8::from(fee == 120)]);

            assert_eq!(read.path, raw.path);
            assert_eq!(read.costs, raw.costs);
            println!(
                "CARRY tag={tag} fee={fee} len={len} setup={} tail={} total={}",
                read.setup - raw.setup,
                read.tail - raw.tail,
                read.total() - raw.total()
            );
        }
    }
}
