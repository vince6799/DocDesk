// 构建脚本：Windows 下把 packaging/windows/DocDesk.ico 嵌入可执行文件（资源管理器、任务栏图标）
fn main() {
    println!("cargo:rerun-if-changed=packaging/windows/DocDesk.ico");
    #[cfg(windows)]
    {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("packaging/windows/DocDesk.ico");
        resource
            .compile()
            .expect("failed to embed Windows icon resource");
    }
}
