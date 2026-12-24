//! Minimal inline hook: a 5 byte jump to a stub near the module, and a trampoline holding the
//! displaced instructions. Only used on prologues checked by signature to be position independent.
use std::ffi::c_void;

#[link(name = "kernel32")]
extern "system" {
    fn VirtualAlloc(a: *mut c_void, n: usize, t: u32, p: u32) -> *mut c_void;
    fn VirtualProtect(a: *mut c_void, n: usize, p: u32, old: *mut u32) -> i32;
    fn FlushInstructionCache(h: isize, a: *const c_void, n: usize) -> i32;
}

pub struct Arena {
    next: usize,
    end: usize,
}

impl Arena {
    /// Executable page within rel32 reach of `near`.
    pub unsafe fn new(near: usize) -> Option<Self> {
        for step in 1..0x6000usize {
            let a = (near & !0xFFFF).checked_sub(step * 0x10000)?;
            let p = VirtualAlloc(a as _, 0x1000, 0x3000, 0x40);
            if !p.is_null() {
                return Some(Self { next: p as usize, end: p as usize + 0x1000 });
            }
        }
        None
    }
    unsafe fn emit(&mut self, b: &[u8]) -> usize {
        assert!(self.next + b.len() <= self.end);
        std::ptr::copy_nonoverlapping(b.as_ptr(), self.next as *mut u8, b.len());
        self.next += b.len();
        self.next - b.len()
    }
    unsafe fn emit_jump(&mut self, to: usize) -> usize {
        let at = self.emit(&[0xFF, 0x25, 0, 0, 0, 0]);
        self.emit(&to.to_le_bytes());
        at
    }
    /// Redirects `target` to `detour`; `len` is the size of the whole instructions replaced.
    /// Returns the address that behaves like the original function.
    pub unsafe fn hook(&mut self, target: usize, len: usize, detour: usize) -> usize {
        let original = std::slice::from_raw_parts(target as *const u8, len).to_vec();
        let tramp = self.emit(&original);
        self.emit_jump(target + len);
        let stub = self.emit_jump(detour);
        let mut patch = vec![0x90u8; len];
        patch[0] = 0xE9;
        patch[1..5].copy_from_slice(&((stub as i64 - (target as i64 + 5)) as i32).to_le_bytes());
        let mut old = 0;
        VirtualProtect(target as _, len, 0x40, &mut old);
        std::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, len);
        VirtualProtect(target as _, len, old, &mut old);
        FlushInstructionCache(-1, target as _, len);
        tramp
    }
}
