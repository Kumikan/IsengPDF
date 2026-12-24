fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/IsengPDF.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/IsengPDF.ico")
        .set("ProductName", "Iseng PDF")
        .set("FileDescription", "Iseng PDF")
        .set("OriginalFilename", "IsengPDF.exe")
        .compile()
}
