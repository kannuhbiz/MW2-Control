fn main() {
    println!("cargo:rerun-if-changed=../src/Mark.ico");
    winresource::WindowsResource::new()
        .set_icon("../src/Mark.ico")
        .set("FileDescription", "MW2 Control • Rust preview")
        .set("ProductName", "MW2 Control")
        .compile()
        .expect("Windows resources");
}
