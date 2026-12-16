// Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
// Shared by the studio, CLI and MCP bridge.
fn main() {
    let icon = std::path::Path::new("packaging/windows/AppIcon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed=Cargo.toml");

    // On Windows every BlazeStitch .exe gets its icon and version metadata from a
    // resource compiled in by winresource. Elsewhere this file is a no-op.
    #[cfg(windows)]
    {
        if !icon.exists() {
            println!(
                "cargo:warning=packaging/windows/AppIcon.ico is missing; \
                 run packaging/windows/make-icon.sh to regenerate it."
            );
            return;
        }
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon.to_str().unwrap());
        res.set("ProductName", "BlazeStitch");
        res.set("FileDescription", "BlazeStitch embroidery studio");
        res.set("CompanyName", "BlazeCode");
        res.set("LegalCopyright", "Copyright BlazeCode and the BlazeStitch authors. Apache-2.0, see NOTICE.");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource compile failed: {e}");
        }
    }
}
