fn main() {
    // `sqlx::migrate!` embeds the files, so a new one must trigger a rebuild.
    println!("cargo:rerun-if-changed=migrations");
}
