//! Passes winhttp.dll calls on to the real one in System32.
//!
//! version.dll, the usual choice, does not work here: a Windows compatibility shim for the game
//! loads the system copy before the game's own imports are looked at.
use std::arch::global_asm;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(n: *const u16) -> usize;
    fn GetProcAddress(m: usize, n: *const u8) -> usize;
    fn GetSystemDirectoryW(b: *mut u16, n: u32) -> u32;
}

include!(concat!(env!("OUT_DIR"), "/proxy.rs"));

static mut REAL: [usize; NAMES.len()] = [0; NAMES.len()];

pub unsafe fn init() {
    let mut buf = [0u16; 300];
    let n = GetSystemDirectoryW(buf.as_mut_ptr(), 260) as usize;
    for (i, c) in "\\winhttp.dll\0".encode_utf16().enumerate() {
        buf[n + i] = c;
    }
    let real = LoadLibraryW(buf.as_ptr());
    for (i, name) in NAMES.iter().enumerate() {
        REAL[i] = GetProcAddress(real, name.as_ptr());
    }
}
