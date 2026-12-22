//! 嵌入 Windows 应用清单（Common Controls v6、DPI 感知、长路径支持）。
//!
//! `TaskDialogIndirect` 等 API 只有在清单声明 `Microsoft.Windows.Common-Controls` 6.0
//! 时才会从 `comctl32.dll` 导出；跨平台构建时也需显式嵌入资源。

fn main() {
    println!("cargo:rerun-if-changed=resources/cc30.rc");
    println!("cargo:rerun-if-changed=resources/cc30.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("resources/cc30.rc", embed_resource::NONE)
            .manifest_required()
            .expect("嵌入 Windows 资源失败");
    }
}
