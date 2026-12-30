fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../apps/desktop/src-tauri/icons/icon.ico");
        res.set("ProductName", "BootTime");
        res.set("FileDescription", "BootTime CLI & MCP Server");
        res.set("CompanyName", "uGoSPA");
        res.set("OriginalFilename", "boottime.exe");
        res.compile()
            .expect("failed to compile Windows icon/version resources for boottime.exe");
    }
}
