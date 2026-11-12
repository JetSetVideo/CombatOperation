//! Greedy box merge: cover the live cells of a 3-D grid with a small set of
//! disjoint boxes, so the game keeps ONE AABB representation (ballistics, LOS,
//! sound occlusion) after fracture.
//!
//! Boxes are in cell coordinates: `min` inclusive, `max` exclusive.
//! Coverage is exact by construction (every live cell in exactly one box, no
//! dead cell in any box); `merge_best` tries all 6 axis orders and keeps the
//! smallest result (cheap: solids are capped at a few hundred cells).

pub type CellBox = ([usize; 3], [usize; 3]);

#[inline]
fn lin(dims: [usize; 3], c: [usize; 3]) -> usize {
    c[0] + dims[0] * (c[1] + dims[1] * c[2])
}

/// Greedy merge growing along `order[0]` first, then `order[1]`, then `order[2]`.
/// `live[i]` must have `dims[0]*dims[1]*dims[2]` entries (x fastest).
pub fn merge_with_order(dims: [usize; 3], live: &[bool], order: [usize; 3]) -> Vec<CellBox> {
    debug_assert_eq!(live.len(), dims[0] * dims[1] * dims[2]);
    let mut used = vec![false; live.len()];
    let mut out = Vec::new();
    let free = |used: &[bool], c: [usize; 3]| {
        let i = lin(dims, c);
        live[i] && !used[i]
    };
    let [a0, a1, a2] = order;
    for k2 in 0..dims[a2] {
        for k1 in 0..dims[a1] {
            for k0 in 0..dims[a0] {
                let mut start = [0usize; 3];
                start[a0] = k0;
                start[a1] = k1;
                start[a2] = k2;
                if !free(&used, start) {
                    continue;
                }
                let mut end = [start[0] + 1, start[1] + 1, start[2] + 1];
                // Grow along each axis in order while the whole new slab is free.
                for &ax in &order {
                    'grow: while end[ax] < dims[ax] {
                        let mut lo = start;
                        let mut hi = end;
                        lo[ax] = end[ax];
                        hi[ax] = end[ax] + 1;
                        for z in lo[2]..hi[2] {
                            for y in lo[1]..hi[1] {
                                for x in lo[0]..hi[0] {
                                    if !free(&used, [x, y, z]) {
                                        break 'grow;
                                    }
                                }
                            }
                        }
                        end[ax] += 1;
                    }
                }
                for z in start[2]..end[2] {
                    for y in start[1]..end[1] {
                        for x in start[0]..end[0] {
                            used[lin(dims, [x, y, z])] = true;
                        }
                    }
                }
                out.push((start, end));
            }
        }
    }
    out
}

/// Smallest greedy cover over the 6 axis orders.
pub fn merge_best(dims: [usize; 3], live: &[bool]) -> Vec<CellBox> {
    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let mut best: Option<Vec<CellBox>> = None;
    for o in ORDERS {
        let m = merge_with_order(dims, live, o);
        if best.as_ref().map_or(true, |b| m.len() < b.len()) {
            best = Some(m);
        }
    }
    best.unwrap_or_default()
}

/// Verify a cover: every live cell in exactly one box, no dead cell covered.
/// Returns Err(description) on the first violation (used by tests + debug asserts).
pub fn check_cover(dims: [usize; 3], live: &[bool], boxes: &[CellBox]) -> Result<(), String> {
    let mut count = vec![0u8; live.len()];
    for (bi, (lo, hi)) in boxes.iter().enumerate() {
        for a in 0..3 {
            if lo[a] >= hi[a] || hi[a] > dims[a] {
                return Err(format!("box {bi} degenerate/out of grid: {lo:?}..{hi:?}"));
            }
        }
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    let i = lin(dims, [x, y, z]);
                    if !live[i] {
                        return Err(format!("box {bi} covers dead cell {:?}", [x, y, z]));
                    }
                    count[i] += 1;
                    if count[i] > 1 {
                        return Err(format!("cell {:?} covered twice (box {bi})", [x, y, z]));
                    }
                }
            }
        }
    }
    for (i, (&l, &c)) in live.iter().zip(&count).enumerate() {
        if l && c != 1 {
            return Err(format!("live cell #{i} not covered"));
        }
    }
    Ok(())
}
