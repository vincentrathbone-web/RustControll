// Same compiler settings as the app's build.rs (Cupertino light).
fn main() {
    let c = slint_build::CompilerConfiguration::new().with_style("cupertino-light".to_owned());
    slint_build::compile_with_config("../../ui-slint/client-home.slint", c).unwrap();
}
