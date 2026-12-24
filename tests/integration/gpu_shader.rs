//! The GPU renderer's WGSL shader parses and validates (no GPU needed).

#![cfg(feature = "graphics")]

#[test]
fn quad_shader_parses_and_validates() {
    // Joined as `core.rs` joins them.
    let source = concat!(
        include_str!("../../src/render/graphics/gpu/quad.wgsl"),
        include_str!("../../src/render/graphics/gpu/shape.wgsl")
    );
    let module = match naga::front::wgsl::parse_str(source) {
        Ok(m) => m,
        Err(e) => panic!("quad.wgsl does not parse:\n{}", e.emit_to_string(source)),
    };
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    );
    if let Err(e) = validator.validate(&module) {
        panic!("quad.wgsl does not validate:\n{}", e.emit_to_string(source));
    }
}
