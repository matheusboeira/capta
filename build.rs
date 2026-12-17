#[cfg(feature = "test-build")]
use std::process::Command;

const RESOURCES: &str = "assets/capta.rc";
const ICON: &str = ["capta.ico", "capta-test.ico"][cfg!(feature = "test-build") as usize];
#[cfg(feature = "test-build")]
const LOCAL_TIME: [&str; 3] = ["-NoProfile", "-Command", "Get-Date -Format 'dd/MM HH:mm'"];

fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo:rerun-if-changed=assets/{ICON}");
    println!("cargo:rustc-env=BUILD_NAME={}", build_name(env!("CARGO_PKG_VERSION")));

    embed_resource::compile(RESOURCES, resource_macros(env!("CARGO_PKG_VERSION"))).manifest_required()
}

#[cfg(not(feature = "test-build"))]
fn build_name(version: &str) -> String {
    version.into()
}

#[cfg(feature = "test-build")]
fn build_name(version: &str) -> String {
    println!("cargo:rerun-if-changed=src");
    let clock = Command::new("powershell").args(LOCAL_TIME).output().map(|output| output.stdout).unwrap_or_default();

    format!("{version} (teste {})", String::from_utf8_lossy(&clock).trim())
}

fn resource_macros(version: &str) -> [String; 3] {
    [
        format!("VERSION_NUMBERS={},0", version.replace('.', ",")),
        format!("VERSION_TEXT=\"{version}\""),
        format!("ICON_FILE=\"{ICON}\""),
    ]
}
