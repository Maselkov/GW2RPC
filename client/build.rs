//! Adds the icon and the version to the programs.

fn main() {
    println!("cargo:rerun-if-changed=assets/RPC.ico");
    println!("cargo:rerun-if-changed=../locales");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/RPC.ico");
        resource.set("ProductName", "GW2RPC");
        resource.set("FileDescription", "GW2RPC - Guild Wars 2 status for Discord");
        resource.compile().expect("the icon could not be added");
    }
}
