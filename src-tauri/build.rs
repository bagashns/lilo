fn main() {
    // Otherwise a new icon only gets into the exe after a clean build.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
