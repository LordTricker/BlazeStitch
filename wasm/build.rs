// Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
// The engine's version is BlazeStitch's own (the Cargo.toml above this one),
// so a release needs no second number bumped.
fn main() {
    let manifest = std::fs::read_to_string("../Cargo.toml").expect("BlazeStitch's Cargo.toml");
    let version = manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("BlazeStitch's version");
    println!("cargo:rustc-env=BLAZESTITCH_VERSION={version}");
    println!("cargo:rerun-if-changed=../Cargo.toml");
}
