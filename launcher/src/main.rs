//! Test launcher: starts ck3.exe with the DLL injected, without touching the game folder.
//! zoc-launcher <ck3.exe> <dll> [game arguments...]
use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;

#[link(name = "kernel32")]
extern "system" {
    fn VirtualAllocEx(h: *mut c_void, a: *mut c_void, n: usize, t: u32, p: u32) -> *mut c_void;
    fn WriteProcessMemory(h: *mut c_void, a: *mut c_void, b: *const c_void, n: usize, w: *mut usize) -> i32;
    fn CreateRemoteThread(h: *mut c_void, s: *mut c_void, n: usize, f: *const c_void, p: *mut c_void, c: u32, i: *mut u32) -> *mut c_void;
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn GetExitCodeThread(h: *mut c_void, c: *mut u32) -> i32;
    fn GetModuleHandleA(n: *const u8) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, n: *const u8) -> *const c_void;
}
#[link(name = "ntdll")]
extern "system" {
    fn NtResumeProcess(h: *mut c_void) -> i32;
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (exe, dll) = (std::path::PathBuf::from(&a[0]), &a[1]);
    let mut child = std::process::Command::new(&exe)
        .args(&a[2..])
        .current_dir(exe.parent().unwrap())
        .creation_flags(0x4) // CREATE_SUSPENDED
        .spawn()
        .expect("start game");
    let h = child.as_raw_handle() as *mut c_void;
    let path: Vec<u16> = dll.encode_utf16().chain([0]).collect();
    unsafe {
        let m = VirtualAllocEx(h, std::ptr::null_mut(), path.len() * 2, 0x3000, 4);
        WriteProcessMemory(h, m, path.as_ptr() as _, path.len() * 2, std::ptr::null_mut());
        let load = GetProcAddress(GetModuleHandleA(b"kernel32.dll\0".as_ptr()), b"LoadLibraryW\0".as_ptr());
        let t = CreateRemoteThread(h, std::ptr::null_mut(), 0, load, m, 0, std::ptr::null_mut());
        let mut code = 0;
        WaitForSingleObject(t, 60000);
        GetExitCodeThread(t, &mut code);
        if t.is_null() || code == 0 {
            eprintln!("injection failed");
            let _ = child.kill();
            std::process::exit(1);
        }
        NtResumeProcess(h);
    }
    println!("{}", child.id());
    let s = child.wait().unwrap();
    println!("exit {s}");
}
