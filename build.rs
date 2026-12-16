fn main() {
    println!("cargo::rerun-if-changed=assets/logo.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new().set_icon("assets/logo.ico").compile().expect("could not embed the icon");
    }
}
