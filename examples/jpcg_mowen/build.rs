#[cfg(windows)]
fn main() -> std::io::Result<()> {
    let icon = "../../packaging/gpui/windows/icon.ico";
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-changed=../../packaging/gpui/PUBLISHER");
    println!("cargo:rerun-if-changed=../../packaging/gpui/COPYRIGHT");
    tauri_winres::WindowsResource::new()
        .set_icon(icon)
        .set(
            "CompanyName",
            include_str!("../../packaging/gpui/PUBLISHER").trim(),
        )
        .set("ProductName", "莫问PVP计算器")
        .set("FileDescription", "莫问PVP计算器 · powered by jpcg")
        .set(
            "LegalCopyright",
            include_str!("../../packaging/gpui/COPYRIGHT").trim(),
        )
        .compile()
}

#[cfg(not(windows))]
fn main() {}
