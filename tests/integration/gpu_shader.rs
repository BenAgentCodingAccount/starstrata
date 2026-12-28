//! The GPU renderer's WGSL shaders parse and validate (no GPU needed, so CI
//! checks them on machines where `gpu_parity.rs` has nothing to run on).

#![cfg(feature = "graphics")]

fn check(name: &str, source: &str) {
    let module = match naga::front::wgsl::parse_str(source) {
        Ok(m) => m,
        Err(e) => panic!("{name} does not parse:\n{}", e.emit_to_string(source)),
    };
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    );
    if let Err(e) = validator.validate(&module) {
        panic!("{name} does not validate:\n{}", e.emit_to_string(source));
    }
}

#[test]
fn quad_shader_parses_and_validates() {
    // Joined as `core.rs` joins them.
    let source = concat!(
        include_str!("../../src/render/graphics/gpu/quad.wgsl"),
        include_str!("../../src/render/graphics/gpu/shape.wgsl")
    );
    check("quad.wgsl", source);
}

#[test]
fn the_shaders_after_the_scene_parse_and_validate() {
    let post = include_str!("../../src/render/graphics/gpu/post/post.wgsl");
    let blur = include_str!("../../src/render/graphics/gpu/post/blur.wgsl");
    check("post.wgsl", post);
    check("blur.wgsl", blur);
}
