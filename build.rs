// The game loads the DLL under the name winhttp.dll, so it exports everything the real one does.
// Each export is a jump through a table that src/proxy.rs fills in.
use std::fmt::Write;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/winhttp_exports.txt");
    let names = std::fs::read_to_string("src/winhttp_exports.txt").unwrap();
    let names: Vec<&str> = names.lines().collect();
    let mut asm = String::from("global_asm!(\n");
    for (i, n) in names.iter().enumerate() {
        println!("cargo:rustc-cdylib-link-arg=/EXPORT:{n}=zoc_{n}");
        writeln!(asm, "\".globl zoc_{n}\", \"zoc_{n}:\", \"jmp qword ptr [rip + {{t}} + {}]\",", i * 8).unwrap();
    }
    writeln!(asm, "t = sym REAL);").unwrap();
    writeln!(asm, "const NAMES: [&str; {}] = [", names.len()).unwrap();
    for n in &names {
        writeln!(asm, "\"{n}\\0\",").unwrap();
    }
    writeln!(asm, "];").unwrap();
    std::fs::write(format!("{}/proxy.rs", std::env::var("OUT_DIR").unwrap()), asm).unwrap();
}
