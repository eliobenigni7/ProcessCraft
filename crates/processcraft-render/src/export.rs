//! In-memory full-diagram export. File capabilities remain the caller's responsibility.
use crate::{Appearance, BpmnScene, DiagramScene, RenderError, TextEngine};
use processcraft_core::{
    ids::ElementSelector,
    model::{BpmnDocument, Capability},
    overlay::Overlay,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Svg,
    Png,
    Pdf,
}
#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub format: ExportFormat,
    pub appearance: Appearance,
    pub scale: f32,
    /// Explicitly accept diagnostics such as omitted geometry or clipped labels.
    pub acknowledge_diagnostics: bool,
}
#[derive(Debug)]
pub struct ExportedDiagram {
    pub bytes: Vec<u8>,
    pub origin: (f64, f64),
    pub logical_size: (f32, f32),
    pub pixel_size: (u32, u32),
    pub diagnostics: Vec<String>,
}
/// Collect the exact diagnostics that export will require the user to acknowledge.
pub fn preflight_diagram(
    document: &BpmnDocument,
    diagram_id: &ElementSelector,
    appearance: Appearance,
    fonts: &mut TextEngine,
    family: &str,
) -> Result<Vec<String>, RenderError> {
    if !matches!(document.capability, Capability::Editable) {
        return Err(RenderError(
            "Document does not have a qualified editable scene",
        ));
    }
    Ok(BpmnScene::build(document, diagram_id, appearance, fonts, family)?.diagnostics)
}
/// Build the same complete scene for SVG and PNG, without editor overlays.
pub fn export_diagram(
    document: &BpmnDocument,
    diagram_id: &ElementSelector,
    options: ExportOptions,
    fonts: &mut TextEngine,
    family: &str,
) -> Result<ExportedDiagram, RenderError> {
    export_diagram_with_overlay(document, diagram_id, options, fonts, family, None)
}
/// [`export_diagram`] with an attribute overlay: activity fills, badges and the
/// legend below the diagram, inside the scene so SVG, PNG and PDF carry the same one.
pub fn export_diagram_with_overlay(
    document: &BpmnDocument,
    diagram_id: &ElementSelector,
    options: ExportOptions,
    fonts: &mut TextEngine,
    family: &str,
    overlay: Option<&Overlay>,
) -> Result<ExportedDiagram, RenderError> {
    if !matches!(document.capability, Capability::Editable) {
        return Err(RenderError(
            "Document does not have a qualified editable scene",
        ));
    }
    let built = BpmnScene::build_with_overlay(
        document,
        diagram_id,
        options.appearance,
        fonts,
        family,
        overlay,
    )?;
    encode(built.scene, built.origin, built.diagnostics, options)
}
/// Encode a finished scene; shared by diagrams and process maps.
pub(crate) fn encode(
    scene: DiagramScene,
    origin: (f64, f64),
    mut diagnostics: Vec<String>,
    options: ExportOptions,
) -> Result<ExportedDiagram, RenderError> {
    if !options.scale.is_finite() || !crate::ZOOM_RANGE.contains(&options.scale) {
        return Err(RenderError("Export scale must be finite within 0.125..8"));
    }
    if options.format == ExportFormat::Pdf {
        diagnostics.push(crate::pdf::OUTLINE_NOTICE.into());
    }
    if !options.acknowledge_diagnostics && !diagnostics.is_empty() {
        return Err(RenderError("Export diagnostics require acknowledgement"));
    }
    let width = (scene.width() * options.scale).ceil() as u32;
    let height = (scene.height() * options.scale).ceil() as u32;
    if options.format != ExportFormat::Pdf
        && (width == 0
            || height == 0
            || width > 16384
            || height > 16384
            || u64::from(width) * u64::from(height) * 4 > 64 * 1024 * 1024)
    {
        return Err(RenderError(
            "Export exceeds 16384-pixel axis or 64 MiB allocation limit",
        ));
    }
    let bytes = match options.format {
        ExportFormat::Png => scene
            .rasterize(options.scale)?
            .encode_png()
            .map_err(|_| RenderError("PNG encoding failed"))?,
        ExportFormat::Svg => {
            let svg = scene.to_svg();
            let old = format!(
                "width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
                scene.width(),
                scene.height(),
                scene.width(),
                scene.height()
            );
            let new = format!(
                "width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\"><g transform=\"scale({})\">",
                options.scale
            );
            // Reported after the acknowledgement gate: nothing is lost relative to
            // the scene, so this is information rather than a lossy diagnostic.
            diagnostics.push(crate::scene::SVG_TEXT_NOTICE.into());
            svg.replacen(&old, &new, 1)
                .replacen("</svg>", "</g></svg>", 1)
                .into_bytes()
        }
        ExportFormat::Pdf => {
            let (bytes, pages) = crate::pdf::export(&scene, options.scale)?;
            diagnostics.push(if pages == 1 {
                "PDF uses 1 A4 landscape page with 24-point margins; a diagram that fits at half the selected scale or more is shrunk onto that page.".into()
            } else {
                format!("PDF uses {pages} A4 landscape page(s), tiled at the selected scale with 24-point margins. Page boundaries can split shapes and labels; reduce scale for fewer pages.")
            });
            bytes
        }
    };
    Ok(ExportedDiagram {
        bytes,
        origin,
        logical_size: (scene.width(), scene.height()),
        pixel_size: (width, height),
        diagnostics,
    })
}
