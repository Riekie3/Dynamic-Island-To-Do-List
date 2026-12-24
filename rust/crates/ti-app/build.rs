//! Embeds the icon, the version information and the manifest in TaskIslandRust.exe.

use std::{env, fs, path::PathBuf};

fn main() {
    // Cargo always sets these for a build script.
    let dir = env::var("CARGO_MANIFEST_DIR")
        .expect("set by Cargo")
        .replace('\\', "/");
    let out = PathBuf::from(env::var("OUT_DIR").expect("set by Cargo"));
    let version = env::var("CARGO_PKG_VERSION").expect("set by Cargo");
    let numbers = version.replace('.', ",");
    let icon = format!("{dir}/../../../src/TaskIsland.App/Assets/TaskIsland.ico");
    let manifest = format!("{dir}/app.manifest");
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-changed=app.manifest");
    // The released program is installed under the name of the old one, so shortcuts and "Start with Windows" keep
    // working.
    let original = if env::var_os("CARGO_FEATURE_FINAL_IDENTITY").is_some() {
        "TaskIsland.exe"
    } else {
        "TaskIslandRust.exe"
    };

    let rc = format!(
        r#"1 ICON "{icon}"
1 24 "{manifest}"

1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "RieSources"
            VALUE "FileDescription", "TaskIsland"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "TaskIsland"
            VALUE "LegalCopyright", L"Copyright \x00A9 2026 RieSources"
            VALUE "OriginalFilename", "{original}"
            VALUE "ProductName", "TaskIsland"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );
    // The Visual C++ runtime goes into the program: a clean Windows does not have VCRUNTIME140.dll, and the installer
    // ships three files only. The other C runtime parts are part of Windows 10 and 11.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Start-up code and runtime must come from the same (static) family, or the linker warns about a mix.
        for lib in ["msvcrt", "vcruntime"] {
            println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:{lib}.lib");
        }
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:libucrt.lib");
        for lib in ["libcmt", "libvcruntime", "ucrt"] {
            println!("cargo:rustc-link-arg-bins=/DEFAULTLIB:{lib}.lib");
        }
    }

    let file = out.join("app.rc");
    fs::write(&file, rc).expect("writing app.rc");
    embed_resource::compile(&file, embed_resource::NONE)
        .manifest_required()
        .expect("embedding icon, version and manifest");
}
