fn main() {
    println!("cargo:rerun-if-changed=assets");
    embed_resource::compile("assets/duckyoke.rc", embed_resource::NONE)
        .manifest_required()
        .expect("compile assets/duckyoke.rc");
}
