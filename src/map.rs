//! The "Zone of Control" map mode.
//!
//! The mode itself, its name and its button are ordinary mod files. What a mod cannot do is
//! compute the colours, so the function the game asks for them is hooked, and the interface is
//! told to ask again when a fort is built, changes hands or changes sides.
use crate::game::*;
use crate::rules::HashMap;
use crate::{cfg, hook};
use std::sync::atomic::{
    AtomicI32, AtomicUsize,
    Ordering::{Relaxed, SeqCst},
};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const KEY: &str = "zone_of_control";

// 0xAARRGGBB
const OWN_FORT: u32 = 0xFF1B4FC4;
const OWN_ZONE: u32 = 0xFF7DB0F2;
const ENEMY_FORT: u32 = 0xFFB31217;
const ENEMY_ZONE: u32 = 0xFFF08A7A;
const OTHER_FORT: u32 = 0xFF6E6250;
const OTHER_ZONE: u32 = 0xFFB5A78E;
const OWN_GAP: u32 = 0xFFF2E3A0;
const EMPTY: u32 = 0xFF55606B;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Own,
    Enemy,
    Other,
}

/// Which sides have a fort next to a barony.
#[derive(Clone, Copy, Default)]
struct Near {
    own: bool,
    enemy: bool,
    other: bool,
}

/// Fill colour and, where two zones overlap, the colour of the stripes.
fn colour(fort: Option<Side>, near: Near, own_land: bool) -> (u32, Option<u32>) {
    match fort {
        Some(Side::Own) => (OWN_FORT, None),
        Some(Side::Enemy) => (ENEMY_FORT, None),
        Some(Side::Other) => (OTHER_FORT, None),
        None if near.own => (OWN_ZONE, near.enemy.then_some(ENEMY_ZONE)),
        None if near.enemy => (ENEMY_ZONE, None),
        None if own_land => (OWN_GAP, None),
        None if near.other => (OTHER_ZONE, None),
        None => (EMPTY, None),
    }
}

/// The player's view: own realm and war allies, enemies, everybody else.
struct View {
    player: Option<(P, u32)>,
    sides: HashMap<u32, (Side, bool)>,
}
impl View {
    unsafe fn new() -> Self {
        Self { player: player().map(|p| (p, top_liege(p))), sides: HashMap::default() }
    }
    /// Side of a holder, and whether they belong to the player's realm.
    unsafe fn side(&mut self, holder: u32) -> (Side, bool) {
        let Some((me, realm)) = self.player else { return (Side::Other, false) };
        *self.sides.entry(holder).or_insert_with(|| {
            let Some(c) = character(holder) else { return (Side::Other, false) };
            let same = top_liege(c) == realm;
            if hostile(me, c) {
                (Side::Enemy, false)
            } else if same || friendly(me, c) {
                (Side::Own, same)
            } else {
                (Side::Other, false)
            }
        })
    }
}

/// (province, fill, stripes) for every barony.
unsafe fn colours() -> Vec<(i32, u32, Option<u32>)> {
    let mut v = View::new();
    let baronies: Vec<Province> = (1..province_count()).filter_map(|i| Province::by_id(i)).filter(|p| p.is_barony()).collect();
    let mut forts: HashMap<i32, Side> = HashMap::default();
    for p in baronies.iter().filter(|p| p.fort_level() >= cfg().min_fort_level) {
        forts.insert(p.id(), v.side(p.controller()).0);
    }
    baronies
        .iter()
        .map(|p| {
            let mut near = Near::default();
            for (n, _) in p.node().neighbours() {
                match forts.get(&n.id()) {
                    Some(Side::Own) => near.own = true,
                    Some(Side::Enemy) => near.enemy = true,
                    Some(Side::Other) => near.other = true,
                    None => {}
                }
            }
            let (fill, stripes) = colour(forts.get(&p.id()).copied(), near, v.side(p.controller()).1);
            (p.id(), fill, stripes)
        })
        .collect()
}

static O_COLOURS: AtomicUsize = AtomicUsize::new(0);
static O_RECOLOUR: AtomicUsize = AtomicUsize::new(0);
static O_UPDATE: AtomicUsize = AtomicUsize::new(0);

/// The `color_mode` of our map mode while the map is being coloured for it, otherwise -1.
static OURS: AtomicI32 = AtomicI32::new(-1);

/// Colours the map for a mode, and waits for `map_colours` to finish in another thread.
unsafe extern "system" fn map_recolour(this: P, mode: P, a: i32, regions: P) {
    OURS.store(if map_mode_is(mode, KEY) { color_mode(mode) as i32 } else { -1 }, SeqCst);
    let f: unsafe extern "system" fn(P, P, i32, P) = std::mem::transmute(O_RECOLOUR.load(Relaxed));
    f(this, mode, a, regions);
}

/// Computes the colours of a `color_mode`. Our mode borrows one from the game.
unsafe extern "system" fn map_colours(mode: u8, regions: P, fill: P, stripes: P, a: u8) {
    let f: unsafe extern "system" fn(u8, P, P, P, u8) = std::mem::transmute(O_COLOURS.load(Relaxed));
    // The original leaves its colours on sea and wasteland.
    f(mode, regions, fill, stripes, a);
    if OURS.load(SeqCst) != mode as i32 {
        return;
    }
    #[cfg(feature = "maptest")]
    crate::log("coloured the map");
    let set = |arr: P, i: i32, c: u32| {
        if i < rd::<i32>(arr, 0xC) {
            wr(rd::<P>(arr, 0), i as usize * 4, c);
        }
    };
    for (id, a, b) in colours() {
        set(fill, id, a);
        set(stripes, id, b.unwrap_or(0));
    }
}

/// Runs once per frame.
unsafe extern "system" fn map_update(interface: P) {
    static SEEN: Mutex<Option<(Instant, Vec<(i32, u32, Option<u32>)>)>> = Mutex::new(None);
    #[cfg(feature = "maptest")]
    maptest(interface);
    let mut seen = SEEN.lock().unwrap();
    if !map_mode_is(map_mode(interface), KEY) {
        *seen = None;
    } else if seen.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_millis(500)) {
        let now = colours();
        if seen.as_ref().is_some_and(|(_, old)| *old != now) {
            redraw_map(interface);
        }
        *seen = Some((Instant::now(), now));
    }
    drop(seen);
    let f: unsafe extern "system" fn(P) = std::mem::transmute(O_UPDATE.load(Relaxed));
    f(interface);
}

#[cfg(feature = "maptest")]
unsafe fn maptest(interface: P) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    static DONE: std::sync::Once = std::sync::Once::new();
    if START.get_or_init(Instant::now).elapsed() > Duration::from_secs(15) {
        DONE.call_once(|| {
            let mode = std::env::var("ZOC_MAP").unwrap_or(KEY.into());
            set_map_mode(interface, &mode);
            let t = Instant::now();
            let c = colours();
            let n = |x: u32| c.iter().filter(|c| c.1 == x).count();
            crate::log(&format!(
                "map mode {mode} set: {}; {} baronies in {} us: own forts {} zones {} gaps {}, enemy forts {} zones {}, other forts {} zones {}, striped {}",
                map_mode_is(map_mode(interface), &mode), c.len(), t.elapsed().as_micros(), n(OWN_FORT), n(OWN_ZONE), n(OWN_GAP),
                n(ENEMY_FORT), n(ENEMY_ZONE), n(OTHER_FORT), n(OTHER_ZONE), c.iter().filter(|c| c.2.is_some()).count()
            ));
        });
    }
}

pub unsafe fn install(arena: &mut hook::Arena) {
    O_COLOURS.store(arena.hook(at(MAP_COLOURS), 7, map_colours as *const () as usize), Relaxed);
    O_RECOLOUR.store(arena.hook(at(MAP_RECOLOUR), 5, map_recolour as *const () as usize), Relaxed);
    O_UPDATE.store(arena.hook(at(MAP_UPDATE), 5, map_update as *const () as usize), Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_the_strongest_claim() {
        let own = Near { own: true, ..Default::default() };
        let both = Near { own: true, enemy: true, other: true };
        assert_eq!(colour(Some(Side::Enemy), both, true), (ENEMY_FORT, None));
        assert_eq!(colour(None, own, false), (OWN_ZONE, None));
        assert_eq!(colour(None, both, true), (OWN_ZONE, Some(ENEMY_ZONE)));
        assert_eq!(colour(None, Near::default(), true), (OWN_GAP, None));
        assert_eq!(colour(None, Near::default(), false), (EMPTY, None));
    }
}
