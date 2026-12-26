fn main() {
    println!("cargo:rerun-if-changed=assets/bzip.ico");
    println!("cargo:rerun-if-changed=assets/bzip.manifest");

    if cfg!(target_os = "windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/bzip.ico");
        res.set_manifest_file("assets/bzip.manifest");
        res.set("ProductName", "bzip");
        res.set("FileDescription", "bzip 2.0 — Ultra-Lightweight Native Windows Archive Manager");
        res.set("CompanyName", "Behrouz Rouzbehani (brouzb)");
        res.set("LegalCopyright", "Copyright (c) 2026 Behrouz Rouzbehani");
        res.set("OriginalFilename", "bzip.exe");
        res.set("ProductVersion", "2.0.1.0");
        res.set("FileVersion", "2.0.1.0");
        if let Err(e) = res.compile() {
            panic!("Failed to compile Windows resources: {e}");
        }
    }
}