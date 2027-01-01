use std::{
    collections::{BTreeSet, HashMap},
    env, fs,
    io::{BufReader, Write},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::Compression::*;

// Deduplicate one sprite scanline at a time across all 120 frames.
// Encode the same premultiplied BGRA values used by the Direct2D upload.
fn atlas(path: &Path) -> Vec<u8> {
    let mut reader = png::Decoder::new(BufReader::new(fs::File::open(path).unwrap()))
        .read_info()
        .unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type, info.bit_depth),
        (1152, 960, png::ColorType::Rgba, png::BitDepth::Eight)
    );
    for p in data.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = (*c as u16 * a / 255) as u8
        }
    }
    let rows = || data.as_chunks::<{ 96 * 4 }>().0.iter();
    let unique: BTreeSet<_> = rows().collect();
    let mut row_ids = HashMap::new();
    let mut palette = HashMap::new();
    let mut colors = Vec::new();
    let mut pixels = Vec::new();
    for (i, row) in unique.into_iter().enumerate() {
        row_ids.insert(row, u16::try_from(i).unwrap());
        for pixel in row.as_chunks::<4>().0 {
            let id = palette.entry(pixel).or_insert_with(|| {
                let id = u16::try_from(colors.len() / 4).unwrap();
                colors.extend_from_slice(pixel);
                id
            });
            pixels.extend_from_slice(&id.to_le_bytes());
        }
    }
    let mut out = Vec::new();
    out.write_all(&(colors.len() as u32).to_le_bytes()).unwrap();
    out.write_all(&colors).unwrap();
    for row in rows() {
        out.write_all(&row_ids[row].to_le_bytes()).unwrap()
    }
    out.write_all(&pixels).unwrap();
    // Cabinet LZMS is built into Windows. Prefix the decoded length for a single allocation.
    unsafe {
        let mut handle = std::ptr::null_mut();
        assert_ne!(
            CreateCompressor(COMPRESS_ALGORITHM_LZMS, std::ptr::null(), &mut handle),
            0
        );
        let mut result = vec![0; out.len() + 4096];
        result[..4].copy_from_slice(&(out.len() as u32).to_le_bytes());
        let mut written = 0;
        let ok = Compress(
            handle,
            out.as_ptr().cast(),
            out.len(),
            result[4..].as_mut_ptr().cast(),
            result.len() - 4,
            &mut written,
        );
        CloseCompressor(handle);
        assert_ne!(ok, 0);
        result.truncate(written + 4);
        result
    }
}
fn main() {
    println!("cargo:rerun-if-changed=assets");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = env::current_dir().unwrap().join("assets/DeskGlimpse.ico");
    let rc = dir.join("desk.rc");
    let res = dir.join("desk.res");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let path = icon.display().to_string().replace('\\', "/");
    fs::write(
        &rc,
        format!(
            r#"1 ICON "{path}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "DeskGlimpse"
   VALUE "ProductName", "DeskGlimpse"
   VALUE "FileVersion", "{version}"
   VALUE "ProductVersion", "{version}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END"#
        ),
    )
    .unwrap();
    println!("cargo:rerun-if-env-changed=RC");
    assert!(
        std::process::Command::new(env::var_os("RC").unwrap_or_else(|| "rc.exe".into()))
            .args(["/nologo", "/c65001", "/fo"])
            .arg(&res)
            .arg(rc)
            .status()
            .expect("Windows SDK rc.exe")
            .success()
    );
    println!("cargo:rustc-link-arg-bin=DeskGlimpse={}", res.display());
    let mut code = String::from("fn asset(path:&str)->Option<&'static [u8]>{match path{");
    let files: BTreeSet<_> = fs::read_dir("assets")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    for path in files {
        if path.extension().is_none_or(|ext| ext != "png") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'));
        let bytes = match name {
            "audio.png" | "pad.png" => fs::read(&path).unwrap(),
            _ => atlas(&path),
        };
        fs::write(dir.join(format!("{name}.bin")), bytes).unwrap();
        code.push_str(&format!(
            "\"/{name}\"=>Some(include_bytes!(concat!(env!(\"OUT_DIR\"),\"/{name}.bin\"))),"
        ));
    }
    code.push_str("_=>None}}");
    fs::write(dir.join("assets.rs"), code).unwrap()
}
