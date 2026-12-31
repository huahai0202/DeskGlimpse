use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=assets");
    let mut code = String::from("fn asset(path:&str)->Option<&'static [u8]>{match path{");
    let mut files: Vec<_> = fs::read_dir("assets")
        .unwrap()
        .flatten()
        .map(|f| f.file_name().into_string().unwrap())
        .collect();
    files.sort();
    for f in files {
        if f.ends_with(".png") {
            assert!(f.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'));
            code.push_str(&format!("\"/{f}\"=>Some(include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/assets/{f}\"))),"));
        }
    }
    code.push_str("_=>None}}");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("assets.rs"),
        code,
    )
    .unwrap();
}
