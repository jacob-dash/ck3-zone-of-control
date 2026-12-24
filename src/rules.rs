//! The zone of control rules themselves, written against a small trait so they can be tested
//! without the game.
//!
//! * A fort covers its own province and every land province next to it.
//! * Entering an enemy zone from outside makes the province you came from the "return province".
//! * Inside the zone you may only go to an enemy fort, back to the return province, or to a
//!   province with at most one uncovered land province between it and the return province.
//! * Water is never covered and can always be entered.
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::hash::{BuildHasherDefault, Hasher};

/// Ids are small and trusted; the default hasher took most of the search time.
#[derive(Default)]
pub struct IdHasher(u64);
impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|b| self.write_u32(*b as u32));
    }
    fn write_i32(&mut self, v: i32) {
        self.write_u32(v as u32);
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (self.0.rotate_left(5) ^ v as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}
pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<IdHasher>>;
pub type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<IdHasher>>;

pub trait World {
    fn is_land(&mut self, p: i32) -> bool;
    /// Fort in `p` that is hostile to the moving army.
    fn hostile_fort(&mut self, p: i32) -> bool;
    /// Fort in `p` held by the moving army's own side.
    fn friendly_fort(&mut self, p: i32) -> bool;
    fn neighbours(&mut self, p: i32) -> Vec<i32>;
    /// Cheap first question: false when no fort at all, whoever holds it, is in or next to `p`.
    fn near_fort(&mut self, _p: i32) -> bool {
        true
    }
}

pub struct Rules<W> {
    pub w: W,
    zone: HashMap<i32, bool>,
    near: HashMap<i32, HashSet<i32>>,
}

impl<W: World> Rules<W> {
    pub fn new(w: W) -> Self {
        Self { w, zone: HashMap::default(), near: HashMap::default() }
    }

    pub fn in_zone(&mut self, p: i32) -> bool {
        if let Some(z) = self.zone.get(&p) {
            return *z;
        }
        let z = self.w.near_fort(p)
            && self.w.is_land(p)
            && (self.w.hostile_fort(p)
                || (!self.w.friendly_fort(p)
                    && self.w.neighbours(p).into_iter().any(|n| self.w.is_land(n) && self.w.hostile_fort(n))));
        self.zone.insert(p, z);
        z
    }

    fn near(&mut self, ret: i32, to: i32) -> bool {
        if let Some(s) = self.near.get(&ret) {
            return s.contains(&to);
        }
        let mut s = HashSet::from_iter([ret]);
        for x in self.w.neighbours(ret) {
            s.insert(x);
            // One sea zone touches a long stretch of coast, so water does not count as "between".
            if self.w.is_land(x) && !self.in_zone(x) {
                s.extend(self.w.neighbours(x));
            }
        }
        let near = s.contains(&to);
        self.near.insert(ret, s);
        near
    }

    /// May an army standing in `from` with return province `ret` step to the neighbour `to`?
    pub fn allowed(&mut self, from: i32, to: i32, ret: i32) -> bool {
        !self.in_zone(from) || !self.w.is_land(to) || self.w.hostile_fort(to) || self.near(ret, to)
    }

    /// Return province after stepping `from` -> `to`. Outside a zone it is the province itself.
    pub fn next_return(&mut self, from: i32, to: i32, ret: i32) -> i32 {
        if !self.in_zone(to) {
            to
        } else if !self.in_zone(from) {
            from
        } else {
            ret
        }
    }

    /// An army that ended up too far from its return province (retreat, a fort changing hands)
    /// starts over from where it stands, so it can never be locked in.
    pub fn settle(&mut self, at: i32, ret: i32) -> i32 {
        if !self.in_zone(at) || (!self.w.hostile_fort(at) && !self.near(ret, at)) {
            return at;
        }
        let around = self.w.neighbours(at);
        if around.into_iter().any(|n| self.allowed(at, n, ret)) { ret } else { at }
    }

    /// Number of leading steps of `path` that are legal, and the return province after them.
    pub fn legal_prefix(&mut self, from: i32, ret: i32, path: &[i32]) -> (usize, i32) {
        let (mut at, mut ret) = (from, ret);
        for (i, &to) in path.iter().enumerate() {
            if !self.allowed(at, to, ret) {
                return (i, ret);
            }
            ret = self.next_return(at, to, ret);
            at = to;
        }
        (path.len(), ret)
    }

    /// Cheapest legal route. The return province depends on the way taken, so it is part of the
    /// search state. `edges` lists the steps the game itself allows with their
    /// cost, asking the closure first because the game's checks are the slow part.
    /// Without a route: every province that can be reached, or None if `max_cost` cut the search.
    pub fn route(
        &mut self,
        from: i32,
        ret: i32,
        goal: i32,
        max_cost: i64,
        mut edges: impl FnMut(i32, &mut dyn FnMut(i32) -> bool) -> Vec<(i32, i64)>,
        mut estimate: impl FnMut(i32) -> i64,
    ) -> Result<(Vec<i32>, i64), Option<HashSet<i32>>> {
        type S = (i32, i32);
        let start = (from, ret);
        let mut best: HashMap<S, (i64, S)> = HashMap::from_iter([(start, (0, start))]);
        let mut cut = false;
        let mut open = BinaryHeap::from([Reverse((estimate(from), 0i64, start))]);
        while let Some(Reverse((_, cost, s))) = open.pop() {
            if best[&s].0 < cost {
                continue;
            }
            if s.0 == goal {
                let (mut path, mut at) = (vec![], s);
                while at != start {
                    path.push(at.0);
                    at = best[&at].1;
                }
                path.reverse();
                return Ok((path, cost));
            }
            for (to, step) in edges(s.0, &mut |to| self.allowed(s.0, to, s.1)) {
                // Outside zones the return province is irrelevant; collapse it to one state.
                let n = (to, self.next_return(s.0, to, s.1));
                let c = cost + step;
                if best.get(&n).is_some_and(|b| b.0 <= c) {
                    continue;
                }
                let f = c + estimate(to);
                if max_cost > 0 && f > max_cost {
                    cut = true;
                    continue;
                }
                best.insert(n, (c, s));
                open.push(Reverse((f, c, n)));
            }
        }
        Err((!cut).then(|| best.keys().map(|s| s.0).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hex-ish grid: 5 columns by `h` rows, 4-connected, id = row * 10 + col.
    struct Grid {
        w: i32,
        h: i32,
        enemy: HashSet<i32>,
        own: HashSet<i32>,
        sea: HashSet<i32>,
    }
    impl World for Grid {
        fn is_land(&mut self, p: i32) -> bool {
            !self.sea.contains(&p)
        }
        fn hostile_fort(&mut self, p: i32) -> bool {
            self.enemy.contains(&p)
        }
        fn friendly_fort(&mut self, p: i32) -> bool {
            self.own.contains(&p)
        }
        fn neighbours(&mut self, p: i32) -> Vec<i32> {
            let (r, c) = (p / 10, p % 10);
            [(r - 1, c), (r + 1, c), (r, c - 1), (r, c + 1)]
                .into_iter()
                .filter(|&(r, c)| r >= 0 && r < self.h && c >= 0 && c < self.w)
                .map(|(r, c)| r * 10 + c)
                .collect()
        }
    }
    fn grid(w: i32, h: i32, enemy: &[i32], own: &[i32], sea: &[i32]) -> Rules<Grid> {
        let s = |x: &[i32]| x.iter().copied().collect();
        Rules::new(Grid { w, h, enemy: s(enemy), own: s(own), sea: s(sea) })
    }
    fn go(r: &mut Rules<Grid>, a: i32, ret: i32, b: i32) -> Option<Vec<i32>> {
        let (w, h, sea) = (r.w.w, r.w.h, r.w.sea.clone());
        let mut g = Grid { w, h, enemy: Default::default(), own: Default::default(), sea };
        r.route(a, ret, b, 0, |p, ok| g.neighbours(p).into_iter().filter(|n| ok(*n)).map(|n| (n, 1)).collect(), |_| 0).ok().map(|x| x.0)
    }

    #[test]
    fn peace_is_untouched() {
        let mut r = grid(5, 7, &[], &[], &[]);
        assert_eq!(go(&mut r, 2, 2, 62).unwrap().len(), 6);
    }

    #[test]
    fn fort_blocks_a_corridor() {
        // three wide, fort in the middle of row 3: every way past goes through its zone
        let mut r = grid(3, 7, &[31], &[], &[]);
        assert_eq!(go(&mut r, 1, 1, 61), None);
        assert_eq!(go(&mut r, 1, 1, 31), Some(vec![11, 21, 31]));
    }

    #[test]
    fn capturing_the_fort_opens_it() {
        let mut r = grid(3, 7, &[], &[31], &[]);
        assert_eq!(go(&mut r, 1, 1, 61).unwrap().len(), 6);
    }

    #[test]
    fn router_goes_around_when_it_can() {
        let mut r = grid(7, 7, &[31], &[], &[]);
        let p = go(&mut r, 1, 1, 61).unwrap();
        assert!(p.len() > 6 && !p.contains(&31));
        assert_eq!(r.legal_prefix(1, 1, &p).0, p.len());
    }

    #[test]
    fn inside_a_zone_only_back_sideways_or_the_fort() {
        let mut r = grid(5, 7, &[32], &[], &[]);
        // entered 22 from 12
        assert!(r.allowed(22, 12, 12));
        assert!(r.allowed(22, 32, 12));
        assert!(r.allowed(22, 21, 12));
        // from the fort onwards is closed, back is open
        assert!(!r.allowed(32, 42, 12));
        assert!(!r.allowed(32, 31, 12));
        assert!(r.allowed(32, 22, 12));
    }

    #[test]
    fn sea_is_always_open_and_never_covered() {
        let mut r = grid(3, 7, &[31], &[], &[2, 12, 22, 32, 42, 52, 62]);
        assert!(r.allowed(31, 32, 1));
        assert!(!r.in_zone(32));
        assert!(go(&mut r, 1, 1, 61).is_some());
    }

    #[test]
    fn a_shared_sea_zone_is_no_way_past_a_coastal_fort() {
        // 0 1 2 on the coast, all touching sea 9; the fort is in 1
        struct Coast;
        impl World for Coast {
            fn is_land(&mut self, p: i32) -> bool {
                p != 9
            }
            fn hostile_fort(&mut self, p: i32) -> bool {
                p == 1
            }
            fn friendly_fort(&mut self, _: i32) -> bool {
                false
            }
            fn neighbours(&mut self, p: i32) -> Vec<i32> {
                match p {
                    0 => vec![1, 9],
                    1 => vec![0, 2, 9],
                    2 => vec![1, 9],
                    _ => vec![0, 1, 2],
                }
            }
        }
        let mut r = Rules::new(Coast);
        assert!(!r.allowed(1, 2, 0));
        assert!(r.allowed(1, 9, 0) && r.allowed(1, 0, 0));
    }

    #[test]
    fn own_fort_province_is_free() {
        let mut r = grid(3, 7, &[31], &[21], &[]);
        assert!(!r.in_zone(21));
        assert!(r.in_zone(41));
    }

    #[test]
    fn never_locked_in() {
        // wherever an army stands, after settling it has at least one legal step
        let mut r = grid(6, 6, &[11, 14, 23, 32, 41, 44], &[], &[]);
        for a in 0..6 {
            for c in 0..6 {
                let at = a * 10 + c;
                for ret in [0, 5, 50, 55, at] {
                    let ret = r.settle(at, ret);
                    let ns = r.w.neighbours(at);
                    assert!(ns.into_iter().any(|n| r.allowed(at, n, ret)), "{at} {ret}");
                }
            }
        }
    }

    #[test]
    fn found_routes_are_legal_and_reversible_state() {
        let mut r = grid(6, 6, &[12, 34, 41], &[], &[]);
        for a in 0..36 {
            for b in 0..36 {
                let (a, b) = (a / 6 * 10 + a % 6, b / 6 * 10 + b % 6);
                if let Some(p) = go(&mut r, a, a, b) {
                    assert_eq!(r.legal_prefix(a, a, &p).0, p.len());
                }
            }
        }
    }
}
