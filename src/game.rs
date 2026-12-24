//! Raw view of the parts of ck3.exe 1.21.2 the mod uses. Every address here is an offset from
//! the image base and is covered by a byte signature, so a patched game is detected, not crashed.
#![allow(non_upper_case_globals)]
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub type P = *mut u8;

static BASE: AtomicUsize = AtomicUsize::new(0);
pub fn set_base(b: usize) {
    BASE.store(b, Relaxed)
}
pub fn at(rva: usize) -> usize {
    BASE.load(Relaxed) + rva
}

pub const ASTAR: usize = 0x2a850b0;
pub const HEURISTIC: usize = 0x2a84790;
pub const EDGE_COST: usize = 0x2a84a30;
pub const SET_PATH: usize = 0x28a0de0;
pub const SET_LOCATION: usize = 0x28a3840;
pub const DAILY_STEP: usize = 0x28a0710;
pub const MOVE_TO: usize = 0x28a0c10;
pub const BASE_LOCATION: usize = 0x289f690;
pub const PROGRESS: usize = 0x28a0330;
pub const HOSTILE: usize = 0x3138df0;
pub const FRIENDLY: usize = 0x31390b0;
pub const CONTROLLER: usize = 0x28cc180;
pub const PUSH_BACK: usize = 0x8d4d30;
pub const LIEGE: usize = 0x2dc3100;
pub const MAP_COLOURS: usize = 0xecd120;
pub const MAP_RECOLOUR: usize = 0xbab070;
pub const MAP_UPDATE: usize = 0xafa180;
#[cfg(feature = "maptest")]
pub const SET_MAP_MODE: usize = 0xb002e0;
#[cfg(feature = "maptest")]
pub const MAP_MODES: usize = 0x8d4be0;
#[cfg(feature = "maptest")]
pub const KEY_HASH: usize = 0x450fb50;
#[cfg(feature = "maptest")]
pub const FIND_MODE: usize = 0x8d5e40;

pub const SIGNATURES: &[(&str, usize, [u8; 16])] = &[
    ("ASTAR", ASTAR, [0x4c, 0x89, 0x44, 0x24, 0x18, 0x48, 0x89, 0x54, 0x24, 0x10, 0x55, 0x53, 0x56, 0x57, 0x41, 0x54]),
    ("HEURISTIC", HEURISTIC, [0x40, 0x56, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83, 0xec, 0x28, 0x4d, 0x8b, 0xf1, 0x4d]),
    ("EDGE_COST", EDGE_COST, [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x48, 0x89, 0x7c, 0x24, 0x18, 0x48]),
    ("SET_PATH", SET_PATH, [0x40, 0x56, 0x57, 0x41, 0x54, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83, 0xec, 0x50, 0x83, 0x79, 0x44]),
    ("SET_LOCATION", SET_LOCATION, [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x6c, 0x24, 0x18, 0x56, 0x57, 0x41, 0x56, 0x48, 0x81]),
    ("DAILY_STEP", DAILY_STEP, [0x40, 0x55, 0x57, 0x48, 0x83, 0xec, 0x38, 0x8b, 0x81, 0x70, 0x01, 0x00, 0x00, 0x48, 0x8b, 0xf9]),
    ("MOVE_TO", MOVE_TO, [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10, 0x48, 0x89, 0x68, 0x18, 0x48, 0x89, 0x70, 0x20, 0x57]),
    ("BASE_LOCATION", BASE_LOCATION, [0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8d, 0x54, 0x24, 0x38, 0x48, 0x8b, 0xd9, 0xe8, 0x8d]),
    ("PROGRESS", PROGRESS, [0x48, 0x89, 0x5c, 0x24, 0x10, 0x57, 0x48, 0x83, 0xec, 0x30, 0x83, 0x79, 0x44, 0x00, 0x48, 0x8b]),
    ("HOSTILE", HOSTILE, [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x57, 0x48, 0x83, 0xec, 0x20, 0x8b]),
    ("FRIENDLY", FRIENDLY, [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x6c, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x48]),
    ("CONTROLLER", CONTROLLER, [0x8b, 0x81, 0xc4, 0x09, 0x00, 0x00, 0x41, 0xba, 0xff, 0xff, 0xff, 0xff, 0x4c, 0x8b, 0xc2, 0x41]),
    ("PUSH_BACK", PUSH_BACK, [0x48, 0x89, 0x5c, 0x24, 0x18, 0x48, 0x89, 0x74, 0x24, 0x20, 0x57, 0x48, 0x83, 0xec, 0x20, 0x48]),
    ("LIEGE", LIEGE, [0x48, 0x8b, 0x81, 0xc8, 0x01, 0x00, 0x00, 0x48, 0x8b, 0x91, 0xc0, 0x01, 0x00, 0x00, 0x48, 0x85]),
    ("MAP_COLOURS", MAP_COLOURS, [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10, 0x4c, 0x89, 0x48, 0x20, 0x88, 0x48, 0x08, 0x55, 0x56]),
    ("MAP_RECOLOUR", MAP_RECOLOUR, [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x6c, 0x24, 0x18, 0x48, 0x89, 0x74, 0x24, 0x20, 0x48]),
    ("MAP_UPDATE", MAP_UPDATE, [0x48, 0x89, 0x5c, 0x24, 0x18, 0x55, 0x56, 0x57, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8d, 0x6c, 0x24]),
];

const GAME_STATE: usize = 0x68DFBA0;
const CHARACTERS: usize = 0x68D6408;
const ARMIES: usize = 0x6A94648;
const MOVEMENT_LOCKED: usize = 0x68E0B68;
const PLAYER: usize = 0x5D705C0;

const TAG_UNIT: u32 = 0x556E6974;
const TAG_CHAR: u32 = 0x43686172;
const TAG_PROV: u32 = 0x50726F76;
const TAG_ARMY: u32 = 0x41726D79;

pub unsafe fn rd<T: Copy>(p: P, off: usize) -> T {
    (p.add(off) as *const T).read_unaligned()
}
pub unsafe fn wr<T>(p: P, off: usize, v: T) {
    (p.add(off) as *mut T).write_unaligned(v)
}
unsafe fn global<T: Copy>(rva: usize) -> T {
    (at(rva) as *const T).read_unaligned()
}

macro_rules! call {
    ($rva:expr, fn($($t:ty),*) -> $r:ty, $($a:expr),*) => {
        (std::mem::transmute::<usize, unsafe extern "system" fn($($t),*) -> $r>(at($rva)))($($a),*)
    };
}
pub(crate) use call;

/// Object in one of the game's id-indexed tables, or None if the id is stale.
unsafe fn lookup(table: usize, id: u32, id_off: usize) -> Option<P> {
    let t: P = global(table);
    let i = id & 0xFF_FFFF;
    if t.is_null() || i >= rd::<u32>(t, 0x2C) {
        return None;
    }
    let o: P = rd(rd::<P>(t, 0x20), i as usize * 16 + 8);
    (!o.is_null() && rd::<u32>(o, id_off) == id).then_some(o)
}

pub unsafe fn character(id: u32) -> Option<P> {
    if id == u32::MAX {
        return None;
    }
    lookup(CHARACTERS, id, 0x18).filter(|c| rd::<u32>(*c, 0x1C) == TAG_CHAR)
}

pub unsafe fn player() -> Option<P> {
    character(global(PLAYER))
}

/// Id of the ruler at the top of a character's realm.
pub unsafe fn top_liege(mut ch: P) -> u32 {
    for _ in 0..8 {
        let up: P = call!(LIEGE, fn(P) -> P, ch);
        if up.is_null() || rd::<u32>(up, 0x1C) != TAG_CHAR || matches!(rd::<u32>(up, 0x18), x if x == u32::MAX || x == rd::<u32>(ch, 0x18)) {
            break;
        }
        ch = up;
    }
    rd(ch, 0x18)
}

/// Date of the running game in the engine's internal unit.
pub unsafe fn date() -> i32 {
    let g: P = global(GAME_STATE);
    if g.is_null() { 0 } else { rd(g, 8) }
}

/// Changes when another game is loaded.
pub unsafe fn map_ptr() -> usize {
    let g: P = global(GAME_STATE);
    if g.is_null() { 0 } else { rd(g, 0xA0) }
}

pub unsafe fn province_count() -> i32 {
    let g: P = global(GAME_STATE);
    if g.is_null() {
        return 0;
    }
    let m: P = rd(g, 0xA0);
    if m.is_null() { 0 } else { rd(m, 0x414C) }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Province(pub P);
impl Province {
    pub unsafe fn by_id(id: i32) -> Option<Self> {
        if id < 1 || id >= province_count() {
            return None;
        }
        let m: P = rd(global::<P>(GAME_STATE), 0xA0);
        Self::of(rd(rd::<P>(m, 0x4140), id as usize * 8))
    }
    pub unsafe fn of(p: P) -> Option<Self> {
        (!p.is_null() && rd::<u32>(p, 0xB24) == TAG_PROV).then_some(Self(p))
    }
    pub unsafe fn id(self) -> i32 {
        rd(self.0, 0x10)
    }
    pub unsafe fn node(self) -> Node {
        Node(rd(rd::<P>(self.0, 8), 0xB0))
    }
    pub unsafe fn fort_level(self) -> i32 {
        rd(self.0, 0xB18)
    }
    /// False for sea, wasteland and other provinces without a barony.
    pub unsafe fn is_barony(self) -> bool {
        rd::<u8>(self.0, 0x831) != 0 && self.node().is_land()
    }
    pub unsafe fn occupied(self) -> bool {
        rd::<u32>(self.0, 0x9C4) != u32::MAX
    }
    pub unsafe fn controller(self) -> u32 {
        let mut out = u32::MAX;
        call!(CONTROLLER, fn(P, *mut u32) -> *mut u32, self.0, &mut out);
        out
    }
}

/// Province as the pathfinder sees it: a node with an inline list of (neighbour, base cost).
#[derive(Clone, Copy, PartialEq)]
pub struct Node(pub P);
impl Node {
    pub unsafe fn id(self) -> i32 {
        rd(self.0, 0)
    }
    pub unsafe fn is_land(self) -> bool {
        rd::<u8>(self.0, 9) != 0
    }
    pub unsafe fn neighbours(self) -> impl Iterator<Item = (Node, P)> {
        let n: i32 = rd(self.0, 4);
        (0..n.max(0) as usize).filter_map(move |i| {
            let e = self.0.add(0x18 + i * 16);
            let to: P = rd(e, 0);
            (!to.is_null()).then(|| (Node(to), e.add(8)))
        })
    }
    pub unsafe fn adjacent(self, id: i32) -> bool {
        self.neighbours().any(|(n, _)| n.id() == id)
    }
}

/// The engine's array of nodes: { ptr, i32 capacity, i32 count, allocator, .. }
pub unsafe fn path_nodes(arr: P) -> Vec<Node> {
    let data: P = rd(arr, 0);
    let n: i32 = rd(arr, 0xC);
    (0..n.max(0) as usize).map(|i| Node(rd(data, i * 8))).collect()
}

#[derive(Clone, Copy)]
pub struct Unit(pub P);
impl Unit {
    pub unsafe fn of(p: P) -> Option<Self> {
        (!p.is_null() && rd::<u32>(p, 0x14) == TAG_UNIT && rd::<u32>(p, 0x10) != u32::MAX).then_some(Self(p))
    }
    pub unsafe fn id(self) -> u32 {
        rd(self.0, 0x10)
    }
    pub unsafe fn is_army(self) -> bool {
        rd::<i32>(self.0, 0x18) == 0
    }
    pub unsafe fn location(self) -> Option<Province> {
        Province::of(rd(self.0, 0x20))
    }
    pub unsafe fn previous(self) -> Option<Province> {
        Province::of(rd(self.0, 0x30))
    }
    pub unsafe fn path(self) -> Vec<Node> {
        path_nodes(self.0.add(0x38))
    }
    pub unsafe fn path_len(self) -> i32 {
        rd(self.0, 0x44)
    }
    /// 0 when marching normally, otherwise one of the retreat states.
    pub unsafe fn state(self) -> i32 {
        rd(self.0, 0x170)
    }
    pub unsafe fn owner(self) -> u32 {
        rd(self.0, 0x174)
    }
    pub unsafe fn arrival(self) -> i32 {
        rd(self.0, 0x180)
    }
    pub unsafe fn is_raiding(self) -> bool {
        lookup(ARMIES, rd(self.0, 0x178), 0x10)
            .filter(|a| rd::<u32>(*a, 0x14) == TAG_ARMY)
            .is_some_and(|a| rd::<u8>(a, 0x1D4) != 0)
    }
    /// Past the point of the march where the next province can no longer be changed.
    pub unsafe fn committed(self) -> bool {
        let mut v = 0i64;
        self.path_len() > 0 && {
            call!(PROGRESS, fn(P, *mut i64) -> *mut i64, self.0, &mut v);
            v > global::<i64>(MOVEMENT_LOCKED)
        }
    }
    pub unsafe fn move_to(self, to: Province) {
        call!(MOVE_TO, fn(P, P, i32, i32) -> (), self.0, to.0, 2, 0)
    }
    /// What the game's own halt command does.
    pub unsafe fn halt(self) {
        let here: P = call!(BASE_LOCATION, fn(P) -> P, self.0);
        call!(MOVE_TO, fn(P, P, i32, i32) -> (), self.0, here, 2, 0)
    }
}

pub unsafe fn at_war(ch: P) -> bool {
    let d: P = rd(ch, 0x1C8);
    !d.is_null() && rd::<i32>(d, 0x348 + 0xC) > 0
}
pub unsafe fn hostile(a: P, b: P) -> bool {
    call!(HOSTILE, fn(P, P, P) -> u8, a, b, std::ptr::null_mut()) != 0
}
pub unsafe fn friendly(a: P, b: P) -> bool {
    call!(FRIENDLY, fn(P, P) -> u8, a, b) != 0
}

/// The interface's current map mode.
pub unsafe fn map_mode(interface: P) -> P {
    rd(interface, 0x6E0)
}
pub unsafe fn map_mode_is(mode: P, key: &str) -> bool {
    !mode.is_null() && string_is(mode.add(0x18), key)
}
/// Which of the game's built-in calculations colours this map mode.
pub unsafe fn color_mode(mode: P) -> u8 {
    rd(mode, 0x60)
}
/// Compares one of the game's std::string objects.
pub unsafe fn string_is(s: P, text: &str) -> bool {
    let data: P = if rd::<u64>(s, 0x18) > 15 { rd(s, 0) } else { s };
    rd::<u64>(s, 0x10) == text.len() as u64 && std::slice::from_raw_parts(data, text.len()) == text.as_bytes()
}
/// Makes the game colour the map again.
pub unsafe fn redraw_map(interface: P) {
    wr(interface, 0x16BC0, 1u8)
}
#[cfg(feature = "maptest")]
pub unsafe fn set_map_mode(interface: P, key: &str) {
    let db = call!(MAP_MODES, fn() -> P,);
    let hash = call!(KEY_HASH, fn(P, P, i32) -> u32, std::ptr::null_mut(), key.as_ptr() as P, key.len() as i32);
    let mode = call!(FIND_MODE, fn(P, u32) -> P, db, hash);
    if map_mode_is(mode, key) {
        call!(SET_MAP_MODE, fn(P, P) -> (), interface, mode)
    }
}
