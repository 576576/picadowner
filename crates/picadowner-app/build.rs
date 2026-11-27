fn main() {
    // Windows 从 exe 资源 ID 1 加载窗口图标，同时资源管理器也用同一个 ico。
    embed_resource::compile("icon.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("嵌入 Windows 图标资源失败");
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=../../assets/icons/icon.ico");
}
