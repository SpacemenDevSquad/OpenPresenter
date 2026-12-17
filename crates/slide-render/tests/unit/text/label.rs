use crate::renderer::SlideRenderer;

#[test]
fn label_is_tight_and_transparent_around_text() {
    let label = SlideRenderer::new()
        .render_label("16.7 ms", 20.0)
        .expect("label");
    assert!(label.width > 0 && label.height > 0);
    assert!(label.height < 40, "height {}", label.height);
    assert!(
        label
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] == 0)
    );
    assert!(
        label
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] == 255)
    );
}
