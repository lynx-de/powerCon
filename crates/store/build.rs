fn main() {
    // The migrations are compiled in; cargo does not see a new file by itself.
    println!("cargo:rerun-if-changed=migrations");
}
