const RESOURCES: &str = "assets/capta.rc";
const ICON: &str = "assets/capta.ico";

fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo:rerun-if-changed={ICON}");

    embed_resource::compile(RESOURCES, embed_resource::NONE).manifest_required()
}
