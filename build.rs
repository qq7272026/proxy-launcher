fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("app.ico");
        res.set("ProductName", "Proxy Launcher");
        res.set("FileDescription", "Proxy Launcher · 代理启动器");
        res.set("CompanyName", "");
        res.compile().expect("compile windows resources");
    }
    println!("cargo:rerun-if-changed=app.ico");
}
