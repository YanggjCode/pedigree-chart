fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let icon = format!("{manifest}/assets/pedigree.ico").replace('\\', "/");
    let out = std::env::var("OUT_DIR").unwrap();
    let rc = format!("{out}/pedigree.rc");
    let obj = format!("{out}/pedigree-res.o");
    std::fs::write(&rc, format!("1 ICON \"{icon}\"\n")).unwrap();
    let status = std::process::Command::new(r"C:\software\mingw64\bin\windres.exe")
        .args(["--target=pe-x86-64", "-O", "coff", "-i", &rc, "-o", &obj])
        .status()
        .expect("windres");
    if !status.success() {
        panic!("windres could not embed the pedigree icon");
    }
    println!("cargo:rustc-link-arg-bins={obj}");
    println!("cargo:rerun-if-changed=assets/pedigree.ico");
}
