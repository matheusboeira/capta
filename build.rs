const RESOURCES: &str = "assets/capta.rc";
const ICON: &str = "assets/capta.ico";

fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo:rerun-if-changed={ICON}");

    embed_resource::compile(RESOURCES, version_macros(env!("CARGO_PKG_VERSION"))).manifest_required()
}

fn version_macros(version: &str) -> [String; 2] {
    [format!("VERSION_NUMBERS={},0", version.replace('.', ",")), format!("VERSION_TEXT=\"{version}\"")]
}
