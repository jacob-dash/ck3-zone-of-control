//! EU4-style zone of control for Crusader Kings III.
//!
//! Three places in the game are hooked:
//! * the A* search used for every army, player or AI: a route that breaks zone of control is
//!   replaced by the cheapest one that does not, or by "no route";
//! * the function that gives a unit its path, so no order can get around the search;
//! * the daily march step, which remembers return provinces and re-plans when forts change hands.
//!
//! Two more hooks colour the map mode (src/map.rs).
mod game;
mod hook;
mod map;
mod proxy;
mod rules;

use game::*;
use rules::{HashMap, HashSet, Rules, World};
use std::ffi::c_void;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

struct Config {
    min_fort_level: i32,
    raiders_exempt: bool,
    enforce: bool,
    stats: bool,
    dir: PathBuf,
}
static CONFIG: OnceLock<Config> = OnceLock::new();
fn cfg() -> &'static Config {
    CONFIG.get().unwrap()
}

static O_ASTAR: AtomicUsize = AtomicUsize::new(0);
static O_SET_PATH: AtomicUsize = AtomicUsize::new(0);
static O_SET_LOCATION: AtomicUsize = AtomicUsize::new(0);
static O_DAILY: AtomicUsize = AtomicUsize::new(0);

struct Stats {
    searches: AtomicU64,
    checked: AtomicU64,
    rerouted: AtomicU64,
    blocked: AtomicU64,
    orders_cut: AtomicU64,
    zone_moves: AtomicU64,
    violations: AtomicU64,
    replans: AtomicU64,
    halts: AtomicU64,
    nanos: AtomicU64,
    war_days: AtomicU64,
    idle_days: AtomicU64,
    locked: AtomicU64,
    retreat_ends: AtomicU64,
    forced: AtomicU64,
    known: AtomicU64,
    remembered: AtomicU64,
    guessed: AtomicU64,
}
static STATS: Stats = Stats {
    searches: AtomicU64::new(0),
    checked: AtomicU64::new(0),
    rerouted: AtomicU64::new(0),
    blocked: AtomicU64::new(0),
    orders_cut: AtomicU64::new(0),
    zone_moves: AtomicU64::new(0),
    violations: AtomicU64::new(0),
    replans: AtomicU64::new(0),
    halts: AtomicU64::new(0),
    nanos: AtomicU64::new(0),
    war_days: AtomicU64::new(0),
    idle_days: AtomicU64::new(0),
    locked: AtomicU64::new(0),
    retreat_ends: AtomicU64::new(0),
    forced: AtomicU64::new(0),
    known: AtomicU64::new(0),
    remembered: AtomicU64::new(0),
    guessed: AtomicU64::new(0),
};
fn inc(c: &AtomicU64) {
    c.fetch_add(1, Relaxed);
}

fn log(s: &str) {
    static F: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();
    let f = F.get_or_init(|| Mutex::new(std::fs::File::create(cfg().dir.join("logs/zone_of_control.log")).ok()));
    if let Some(f) = f.lock().unwrap().as_mut() {
        let _ = writeln!(f, "{s}");
    }
}

// ---------------------------------------------------------------- return provinces

/// A unit's stay in a province. All four values are in the save, so the return province found
/// under this key is right again after loading any save.
type Stay = (u32, i32, i32, i32);
struct Journal {
    map: HashMap<Stay, i32>,
    file: Option<std::fs::File>,
}
const KEEP: usize = 200_000;

fn journal() -> &'static Mutex<Journal> {
    static J: OnceLock<Mutex<Journal>> = OnceLock::new();
    J.get_or_init(|| {
        let path = cfg().dir.join("zone_of_control_returns.bin");
        let mut raw = vec![];
        if let Ok(mut f) = std::fs::File::open(&path) {
            let _ = f.read_to_end(&mut raw);
        }
        let from = (raw.len() / 20).saturating_sub(KEEP) * 20;
        if from > 0 {
            let _ = std::fs::write(&path, &raw[from..raw.len() / 20 * 20]);
        }
        let int = |c: &[u8], i: usize| i32::from_le_bytes(c[i * 4..i * 4 + 4].try_into().unwrap());
        let map = raw[from..]
            .chunks_exact(20)
            .map(|c| ((int(c, 0) as u32, int(c, 1), int(c, 2), int(c, 3)), int(c, 4)))
            .collect();
        let file = std::fs::OpenOptions::new().create(true).append(true).open(&path).ok();
        Mutex::new(Journal { map, file })
    })
}

unsafe fn stay(u: Unit, loc: Province) -> Stay {
    (u.id(), loc.id(), u.previous().map_or(0, |p| p.id()), u.arrival())
}

unsafe fn remember(u: Unit, loc: Province, ret: i32) {
    let k = stay(u, loc);
    let mut j = journal().lock().unwrap();
    if j.map.insert(k, ret) != Some(ret) {
        if let Some(f) = j.file.as_mut() {
            let mut b = [0u8; 20];
            for (i, v) in [k.0 as i32, k.1, k.2, k.3, ret].iter().enumerate() {
                b[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            let _ = f.write_all(&b);
        }
    }
}

unsafe fn return_province(r: &mut Rules<Army>, u: Unit, loc: Province) -> i32 {
    let at = loc.id();
    if !r.in_zone(at) {
        return at;
    }
    let known = journal().lock().unwrap().map.get(&stay(u, loc)).copied();
    inc(if known.is_some() { &STATS.remembered } else { &STATS.guessed });
    let ret = known.unwrap_or_else(|| match u.previous() {
        Some(p) if loc.node().adjacent(p.id()) && !r.in_zone(p.id()) => p.id(),
        _ => at,
    });
    r.settle(at, ret)
}

// ---------------------------------------------------------------- the world as one army sees it

struct Army {
    owner: P,
    hostile: HashMap<u32, bool>,
    near_fort: Arc<Vec<bool>>,
}

/// Provinces with a fort in or next to them, rebuilt once per day of the game.
unsafe fn near_forts() -> Arc<Vec<bool>> {
    static M: Mutex<Option<(i32, usize, Arc<Vec<bool>>)>> = Mutex::new(None);
    let (day, map) = (date(), map_ptr());
    let mut m = M.lock().unwrap();
    if let Some((d, p, v)) = m.as_ref() {
        if (*d, *p) == (day, map) {
            return v.clone();
        }
    }
    let mut v = vec![false; province_count().max(0) as usize];
    for i in 1..province_count() {
        if let Some(p) = Province::by_id(i).filter(|p| p.fort_level() >= cfg().min_fort_level) {
            v[i as usize] = true;
            for (n, _) in p.node().neighbours() {
                if let Some(x) = v.get_mut(n.id() as usize) {
                    *x = true;
                }
            }
        }
    }
    let v = Arc::new(v);
    *m = Some((day, map, v.clone()));
    v
}
impl Army {
    /// None when zone of control cannot matter to this unit.
    unsafe fn subject(u: Unit) -> Option<Self> {
        if !u.is_army() || u.state() != 0 || (cfg().raiders_exempt && u.is_raiding()) {
            return None;
        }
        let owner = character(u.owner())?;
        at_war(owner).then(|| Self { owner, hostile: HashMap::default(), near_fort: near_forts() })
    }
    unsafe fn fort_holder(p: i32) -> Option<u32> {
        let p = Province::by_id(p)?;
        (p.fort_level() >= cfg().min_fort_level).then(|| p.controller())
    }
}
impl World for Army {
    fn near_fort(&mut self, p: i32) -> bool {
        self.near_fort.get(p as usize).copied().unwrap_or(false)
    }
    fn is_land(&mut self, p: i32) -> bool {
        unsafe { Province::by_id(p).is_some_and(|p| p.node().is_land()) }
    }
    fn hostile_fort(&mut self, p: i32) -> bool {
        unsafe {
            let Some(id) = Self::fort_holder(p) else { return false };
            let owner = self.owner;
            *self.hostile.entry(id).or_insert_with(|| character(id).is_some_and(|c| hostile(owner, c)))
        }
    }
    fn friendly_fort(&mut self, p: i32) -> bool {
        unsafe { Self::fort_holder(p).and_then(|id| character(id)).is_some_and(|c| friendly(self.owner, c)) }
    }
    fn neighbours(&mut self, p: i32) -> Vec<i32> {
        unsafe { Province::by_id(p).map_or(vec![], |p| p.node().neighbours().map(|n| n.0.id()).collect()) }
    }
}

/// Return province at `start` for a search that begins there, following the unit's current
/// march when the search starts further along it (queued orders, committed marches).
unsafe fn return_at(r: &mut Rules<Army>, u: Unit, start: i32) -> i32 {
    let Some(loc) = u.location() else { return start };
    let mut ret = return_province(r, u, loc);
    let mut at = loc.id();
    if at == start {
        return ret;
    }
    for n in u.path() {
        ret = r.next_return(at, n.id(), ret);
        at = n.id();
        if at == start {
            return r.settle(at, ret);
        }
    }
    start
}

/// Where an army can get to, kept for the day: the AI asks about many targets per army, and
/// "no route" is the costly answer.
type Trip = (u32, i32, i32, u32, u32);
struct Reach {
    date: i32,
    map: HashMap<Trip, HashSet<i32>>,
}
static REACH: Mutex<Option<Reach>> = Mutex::new(None);

unsafe fn out_of_reach(k: &Trip, goal: i32) -> bool {
    let r = REACH.lock().unwrap();
    r.as_ref().filter(|r| r.date == date()).and_then(|r| r.map.get(k)).is_some_and(|s| !s.contains(&goal))
}
unsafe fn keep_reach(k: Trip, s: HashSet<i32>) {
    let mut r = REACH.lock().unwrap();
    if r.as_ref().is_none_or(|r| r.date != date()) {
        *r = Some(Reach { date: date(), map: HashMap::default() });
    }
    r.as_mut().unwrap().map.insert(k, s);
}

/// Units past the point of no return on a step that became illegal under way.
static LOCKED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

// ---------------------------------------------------------------- hooks

unsafe extern "system" fn astar(src: P, dst: P, out: P, n: i32, alloc: P, finder: P) -> u8 {
    let f: unsafe extern "system" fn(P, P, P, i32, P, P) -> u8 = std::mem::transmute(O_ASTAR.load(Relaxed));
    let found = f(src, dst, out, n, alloc, finder);
    inc(&STATS.searches);
    if found == 0 || !cfg().enforce {
        return found;
    }
    let Some(unit) = Unit::of(rd(finder, 0x10)) else { return found };
    let Some(army) = Army::subject(unit) else { return found };
    let t = std::time::Instant::now();
    inc(&STATS.checked);
    let mut r = Rules::new(army);
    let (from, goal) = (Node(src).id(), Node(dst).id());
    let ret = return_at(&mut r, unit, from);
    let ids: Vec<i32> = path_nodes(out).iter().map(|n| n.id()).collect();
    let result = if r.legal_prefix(from, ret, &ids).0 == ids.len() {
        1
    } else {
        // Same passability check and costs as the game's own search.
        type Passable = unsafe extern "system" fn(P, P, P) -> u8;
        let passable: Passable = rd(rd::<P>(finder, 0), 0);
        let edges = |p: i32, ok: &mut dyn FnMut(i32) -> bool| {
            let Some(a) = Province::by_id(p).map(|p| p.node()) else { return vec![] };
            a.neighbours()
                .filter(|(b, _)| ok(b.id()) && passable(finder, a.0, b.0) != 0)
                .map(|(b, base)| {
                    let mut c = 0i64;
                    call!(EDGE_COST, fn(*mut i64, P, P, P, P, P) -> P, &mut c, base, a.0, b.0, finder.add(0x18), finder.add(0x20));
                    (b.id(), c)
                })
                .collect()
        };
        let estimate = |p: i32| {
            let mut c = 0i64;
            if let Some(p) = Province::by_id(p) {
                call!(HEURISTIC, fn(P, *mut i64, P, P) -> P, finder, &mut c, p.node().0, dst);
            }
            c
        };
        wr(out, 0xC, 0i32);
        let trip = (unit.id(), from, ret, rd(finder, 8), rd(finder, 0x28));
        let route = if out_of_reach(&trip, goal) {
            inc(&STATS.known);
            Err(None)
        } else {
            r.route(from, ret, goal, rd(finder, 0x40), edges, estimate)
        };
        match route {
            Ok((path, cost)) => {
                for p in path {
                    let node = Province::by_id(p).unwrap().node().0;
                    call!(PUSH_BACK, fn(P, *const P) -> P, out, &node);
                }
                wr(out, 0x128, cost);
                inc(&STATS.rerouted);
                1
            }
            Err(reach) => {
                if let Some(s) = reach {
                    keep_reach(trip, s);
                }
                wr(out, 0x128, 0i64);
                inc(&STATS.blocked);
                0
            }
        }
    };
    STATS.nanos.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    result
}

unsafe extern "system" fn set_path(unit: P, path: P, flags: i32) {
    let f: unsafe extern "system" fn(P, P, i32) = std::mem::transmute(O_SET_PATH.load(Relaxed));
    let full: i32 = rd(path, 0xC);
    if full > 0 && cfg().enforce {
        if let Some((u, army)) = Unit::of(unit).and_then(|u| Some((u, Army::subject(u)?))) {
            let queued = u.path();
            let start = if flags & 1 != 0 {
                queued.last().map(|n| n.id())
            } else if u.committed() {
                queued.first().map(|n| n.id())
            } else {
                None
            };
            if let Some(start) = start.or(u.location().map(|l| l.id())) {
                let mut r = Rules::new(army);
                let ret = return_at(&mut r, u, start);
                let mut ids: Vec<i32> = path_nodes(path).iter().map(|n| n.id()).collect();
                let lead = usize::from(ids.first() == Some(&start));
                ids.drain(..lead);
                let ok = r.legal_prefix(start, ret, &ids).0;
                if ok < ids.len() {
                    inc(&STATS.orders_cut);
                    if ok == 0 {
                        return;
                    }
                    wr(path, 0xC, (lead + ok) as i32);
                    f(unit, path, flags);
                    wr(path, 0xC, full);
                    return;
                }
            }
        }
    }
    f(unit, path, flags)
}

unsafe extern "system" fn set_location(unit: P, prov: P, flags: P) {
    let f: unsafe extern "system" fn(P, P, P) = std::mem::transmute(O_SET_LOCATION.load(Relaxed));
    let before = Unit::of(unit).and_then(|u| Some((u, u.location()?, Province::of(prov)?)));
    let Some((u, from, to)) = before.filter(|(u, a, b)| u.is_army() && a.id() != b.id()) else {
        return f(unit, prov, flags);
    };
    let mut note = None;
    if let Some(army) = Army::subject(u) {
        let mut r = Rules::new(army);
        let (a, b) = (from.id(), to.id());
        let ret = return_province(&mut r, u, from);
        if from.node().adjacent(b) {
            if r.in_zone(a) {
                inc(&STATS.zone_moves);
                let locked = LOCKED.lock().unwrap().as_mut().is_some_and(|l| l.remove(&u.id()));
                if locked {
                    inc(&STATS.locked);
                } else if r.allowed(a, b, ret) {
                } else if !flags.is_null() && rd::<u8>(flags, 1) != 0 {
                    // Last step of a retreat: the game has already cleared the unit's state.
                    inc(&STATS.retreat_ends);
                } else if !marching(u) {
                    inc(&STATS.forced);
                } else {
                    inc(&STATS.violations);
                    if STATS.violations.load(Relaxed) < 200 {
                        log(&format!("violation: unit {} {a} -> {b}, return province {ret}, date {}, flags {:?}", u.id(), date(), rd::<[u8; 3]>(flags, 0)));
                    }
                }
            }
            if r.in_zone(b) {
                note = Some(r.next_return(a, b, ret));
            }
        }
    }
    f(unit, prov, flags);
    if let Some(ret) = note {
        remember(u, to, ret);
    }
}

thread_local!(static MARCHING: std::cell::Cell<u32> = const { std::cell::Cell::new(u32::MAX) });
/// False when the game itself puts the unit somewhere (events, effects) outside its own march.
fn marching(u: Unit) -> bool {
    MARCHING.get() == unsafe { u.id() }
}

unsafe extern "system" fn daily(unit: P) {
    let f: unsafe extern "system" fn(P) = std::mem::transmute(O_DAILY.load(Relaxed));
    if cfg().enforce {
        check_march(unit);
    }
    MARCHING.set(Unit::of(unit).map_or(u32::MAX, |u| u.id()));
    f(unit);
    MARCHING.set(u32::MAX);
    #[cfg(feature = "selftest")]
    try_illegal_orders(unit);
    if cfg().stats {
        if let Some(u) = Unit::of(unit).filter(|u| u.is_army() && character(u.owner()).is_some_and(|c| at_war(c))) {
            inc(&STATS.war_days);
            if u.path_len() == 0 {
                inc(&STATS.idle_days);
            }
        }
        report();
    }
}

/// Forts change hands and wars start while an army marches, so what is left of its way is
/// checked right before every daily step.
unsafe fn check_march(unit: P) {
    let Some(u) = Unit::of(unit).filter(|u| u.path_len() > 0) else { return };
    let Some(army) = Army::subject(u) else { return };
    let Some(loc) = u.location() else { return };
    let mut r = Rules::new(army);
    let ids: Vec<i32> = u.path().iter().map(|n| n.id()).collect();
    let ret = return_province(&mut r, u, loc);
    let ok = r.legal_prefix(loc.id(), ret, &ids).0;
    if ok == ids.len() {
        return;
    }
    if ok == 0 && u.committed() {
        LOCKED.lock().unwrap().get_or_insert_default().insert(u.id());
        return;
    }
    inc(&STATS.replans);
    if let Some(g) = Province::by_id(*ids.last().unwrap()) {
        u.move_to(g);
    }
    let now: Vec<i32> = u.path().iter().map(|n| n.id()).collect();
    if now == ids {
        inc(&STATS.halts);
        u.halt();
    }
}

/// Gives idle armies inside a zone the orders a player might try: straight to every neighbour the
/// rules forbid, and to the provinces behind it. Test builds only.
#[cfg(feature = "selftest")]
unsafe fn try_illegal_orders(unit: P) {
    static N: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
    let Some(u) = Unit::of(unit).filter(|u| u.path_len() == 0) else { return };
    let (Some(army), Some(loc)) = (Army::subject(u), u.location()) else { return };
    let mut r = Rules::new(army);
    let at = loc.id();
    if !r.in_zone(at) {
        return;
    }
    let ret = return_province(&mut r, u, loc);
    for n in r.w.neighbours(at) {
        let mut try_order = |to: i32| {
            let Some(p) = Province::by_id(to) else { return };
            u.move_to(p);
            let ids: Vec<i32> = u.path().iter().map(|n| n.id()).collect();
            let legal = r.legal_prefix(at, ret, &ids).0 == ids.len();
            inc(&N[if ids.is_empty() { 1 } else if legal { 2 } else { 3 }]);
            if !ids.is_empty() {
                u.halt();
                if u.path_len() > 0 {
                    inc(&N[4]);
                }
            }
        };
        let legal = Rules::new(Army::subject(u).unwrap()).allowed(at, n, ret);
        if !legal {
            inc(&N[0]);
            try_order(n);
            for far in Province::by_id(n).unwrap().node().neighbours().map(|x| x.0.id()).filter(|x| *x != at) {
                try_order(far);
            }
        }
    }
    let n = N[0].load(Relaxed);
    if n > 0 && n % 50 == 0 {
        log(&format!("selftest: forbidden steps {n}, orders refused {}, sent another way {}, ILLEGAL {}, not halted {}",
            N[1].load(Relaxed), N[2].load(Relaxed), N[3].load(Relaxed), N[4].load(Relaxed)));
    }
}

unsafe fn report() {
    static LAST: AtomicI32 = AtomicI32::new(0);
    static FIRST: OnceLock<std::time::Instant> = OnceLock::new();
    let now = date();
    let last = LAST.load(Relaxed);
    // the engine counts hours
    if now - last < 24 * 30 && now >= last || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    let t0 = FIRST.get_or_init(std::time::Instant::now);
    if last == 0 {
        let mut h = std::collections::BTreeMap::new();
        for i in 1..province_count() {
            if let Some(p) = Province::by_id(i).filter(|p| p.node().is_land()) {
                *h.entry(p.fort_level()).or_insert(0) += 1;
            }
        }
        log(&format!("fort levels (level: provinces) {h:?}"));
    }
    let occupied = (1..province_count()).filter(|&i| Province::by_id(i).is_some_and(|p| p.occupied())).count();
    let g = |c: &AtomicU64| c.load(Relaxed);
    let s = &STATS;
    log(&format!(
        "date {now} t={}s searches={} checked={} rerouted={} blocked={} orders_cut={} zone_moves={} violations={} replans={} halts={} ms={} war_days={} idle_days={} occupied={occupied} locked={} known={} remembered={} guessed={} retreat_ends={} forced={}",
        t0.elapsed().as_secs(), g(&s.searches), g(&s.checked), g(&s.rerouted), g(&s.blocked), g(&s.orders_cut),
        g(&s.zone_moves), g(&s.violations), g(&s.replans), g(&s.halts), g(&s.nanos) / 1_000_000, g(&s.war_days), g(&s.idle_days), g(&s.locked), g(&s.known), g(&s.remembered), g(&s.guessed), g(&s.retreat_ends), g(&s.forced)
    ));
}

// ---------------------------------------------------------------- startup

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> usize;
}

fn user_dir() -> Option<PathBuf> {
    for a in std::env::args() {
        if let Some(d) = a.trim_start_matches('-').strip_prefix("userdir=") {
            return Some(PathBuf::from(d.trim_matches('"')));
        }
    }
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    [home.join("Documents"), home.join("OneDrive/Documents")]
        .into_iter()
        .map(|d| d.join("Paradox Interactive/Crusader Kings III"))
        .find(|d| d.is_dir())
}

unsafe fn start() {
    let exe = std::env::current_exe().unwrap_or_default();
    if !exe.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("ck3")) {
        return;
    }
    let Some(dir) = user_dir() else { return };
    let env = |k: &str| std::env::var(k).ok();
    // Active only while the mod is enabled in the launcher's playset.
    let enabled = std::fs::read_to_string(dir.join("dlc_load.json")).is_ok_and(|s| s.contains("mod/zone_of_control.mod"));
    if !enabled && env("ZOC_FORCE").is_none() && !cfg!(feature = "maptest") {
        return;
    }
    let ini = std::fs::read_to_string(dir.join("mod/zone_of_control/zone_of_control.ini")).unwrap_or_default();
    let get = |k: &str, d: i32| {
        env(&format!("ZOC_{}", k.to_uppercase()))
            .or_else(|| {
                ini.lines()
                    .filter_map(|l| l.split('#').next()?.split_once('='))
                    .find(|(n, _)| n.trim() == k)
                    .map(|(_, v)| v.to_string())
            })
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(d)
    };
    let _ = CONFIG.set(Config {
        min_fort_level: get("min_fort_level", 5).max(1),
        raiders_exempt: get("raiders_exempt", 1) != 0,
        enforce: get("enforce", 1) != 0,
        stats: get("stats", 0) != 0,
        dir,
    });
    let base = GetModuleHandleW(std::ptr::null());
    set_base(base);
    for (name, rva, sig) in SIGNATURES {
        if std::slice::from_raw_parts((base + rva) as *const u8, 16) != sig {
            log(&format!("not active: this version of the game is not supported ({name} differs)"));
            return;
        }
    }
    let Some(mut arena) = hook::Arena::new(base) else {
        log("not active: no memory near the game");
        return;
    };
    // The game is not running yet, so the originals can be stored after patching.
    O_ASTAR.store(arena.hook(at(ASTAR), 5, astar as *const () as usize), Relaxed);
    O_SET_PATH.store(arena.hook(at(SET_PATH), 7, set_path as *const () as usize), Relaxed);
    O_SET_LOCATION.store(arena.hook(at(SET_LOCATION), 5, set_location as *const () as usize), Relaxed);
    O_DAILY.store(arena.hook(at(DAILY_STEP), 7, daily as *const () as usize), Relaxed);
    map::install(&mut arena);
    let c = cfg();
    log(&format!("active: fort level {}+ projects a zone, raiders exempt: {}, enforce: {}", c.min_fort_level, c.raiders_exempt, c.enforce));
}

#[no_mangle]
unsafe extern "system" fn DllMain(_: *mut c_void, reason: u32, _: *mut c_void) -> i32 {
    if reason == 1 {
        proxy::init();
        start();
    }
    1
}
