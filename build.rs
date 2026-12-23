#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    println!("cargo:rerun-if-changed=assets/Aspa.ico");
    println!("cargo:rerun-if-changed=src/native/Aspa.rc");
    embed_resource::compile_for("src/native/Aspa.rc", ["aspa"], embed_resource::NONE)
        .manifest_required()
        .expect("Failed to embed the Aspa icon");
}
