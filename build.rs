use std::{env, fs, path::PathBuf, process::Command};

// 一个图案同时供资源管理器、托盘和设置面板使用。
fn icon(n: u32) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let axis = |v: u32| ((v as f32 + 0.5) / n as f32 - 0.5).abs() * 32.;
            let (a, b) = (axis(x), axis(y));
            let d = (a - 8.).max(0.).hypot((b - 8.).max(0.));
            let alpha = ((7.5 - d) * 255.).clamp(0., 255.) as u8;
            let mark = (a.max(b) >= 7. && a.max(b) <= 10. && a.min(b) > 2.) || a.hypot(b) < 3.;
            let color = if mark {
                [255, 255, 255, alpha]
            } else {
                [0, 158 - (y * 48 / n) as u8, 244, alpha]
            };
            pixels.extend(color);
        }
    }
    pixels
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("icon.rgba"), icon(32)).unwrap();
    let sizes = [16u32, 24, 32, 48, 64];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::<u8>::new();
    for n in sizes {
        let offset = (6 + 16 * sizes.len() + data.len()) as u32;
        let bytes = 4 * n * n + 4 * n.div_ceil(32) * n;
        header.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        header.extend((bytes + 40).to_le_bytes());
        header.extend(offset.to_le_bytes());
        for v in [40, n, 2 * n, 0x00200001, 0, bytes, 0, 0, 0, 0] {
            data.extend(v.to_le_bytes());
        }
        for p in icon(n).chunks_exact(4) {
            data.extend([p[2], p[1], p[0], p[3]]);
        }
        data.resize((offset + 40 + bytes) as usize - 6 - 16 * sizes.len(), 0);
    }
    header.extend(data);
    fs::write(out.join("focus.ico"), header).unwrap();
    fs::write(
        out.join("focus.rc"),
        r#"
1 ICON "focus.ico"
1 VERSIONINFO
 FILEVERSION 1,0,0,0
 PRODUCTVERSION 1,0,0,0
 FILEOS 0x40004
 FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "FocusHighlight"
   VALUE "ProductName", "FocusHighlight"
   VALUE "FileVersion", "1.0.0"
   VALUE "ProductVersion", "1.0.0"
   VALUE "OriginalFilename", "FocusHighlight.exe"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#,
    )
    .unwrap();
    let kits =
        PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join(r"Windows Kits\10\bin");
    let rc = fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join(r"x64\rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    assert!(
        Command::new(rc)
            .current_dir(&out)
            .args(["/nologo", "focus.rc"])
            .status()
            .expect("Windows SDK rc.exe")
            .success()
    );
    println!("cargo:rustc-link-arg={}", out.join("focus.res").display());
    // 只有配置面板需要这些导入。避免托盘进程在启动时引入 OpenGL。
    println!("cargo:rustc-link-lib=delayimp");
    for library in ["opengl32", "shlwapi", "ole32", "imm32", "uxtheme"] {
        println!("cargo:rustc-link-arg=/DELAYLOAD:{library}.dll");
    }
}
