use super::*;
use crate::PartTag;

type SyntheticLayer<'a> = (&'a str, bool, u8, (i32, i32, i32, i32), Option<u32>);

fn build_synthetic_psd(width: u32, height: u32, layers: &[SyntheticLayer<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"8BPS");
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&[0u8; 6]);
    out.extend_from_slice(&4u16.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&8u16.to_be_bytes());
    out.extend_from_slice(&3u16.to_be_bytes());

    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());

    let mut layer_info = Vec::new();
    let count = i16::try_from(layers.len()).expect("layer count fits i16");
    layer_info.extend_from_slice(&count.to_be_bytes());

    for &(name, visible, opacity, (left, top, right, bottom), lsct) in layers {
        layer_info.extend_from_slice(&top.to_be_bytes());
        layer_info.extend_from_slice(&left.to_be_bytes());
        layer_info.extend_from_slice(&bottom.to_be_bytes());
        layer_info.extend_from_slice(&right.to_be_bytes());
        layer_info.extend_from_slice(&0u16.to_be_bytes());
        layer_info.extend_from_slice(b"8BIM");
        layer_info.extend_from_slice(b"norm");
        layer_info.push(opacity);
        layer_info.push(0);
        layer_info.push(if visible { 0 } else { 0x02 });
        layer_info.push(0);

        let mut extra = Vec::new();
        extra.extend_from_slice(&0u32.to_be_bytes());
        extra.extend_from_slice(&0u32.to_be_bytes());
        let name_bytes = name.as_bytes();
        extra.push(u8::try_from(name_bytes.len()).expect("name fits u8"));
        extra.extend_from_slice(name_bytes);
        let pad = (4 - ((1 + name_bytes.len()) % 4)) % 4;
        extra.extend(std::iter::repeat_n(0u8, pad));

        if let Some(divider) = lsct {
            extra.extend_from_slice(b"8BIM");
            extra.extend_from_slice(b"lsct");
            extra.extend_from_slice(&4u32.to_be_bytes());
            extra.extend_from_slice(&divider.to_be_bytes());
        }

        layer_info.extend_from_slice(&u32::try_from(extra.len()).expect("extra fits u32").to_be_bytes());
        layer_info.extend_from_slice(&extra);
    }

    let mut lm_section = Vec::new();
    lm_section.extend_from_slice(&u32::try_from(layer_info.len()).expect("layer_info fits u32").to_be_bytes());
    lm_section.extend_from_slice(&layer_info);

    out.extend_from_slice(&u32::try_from(lm_section.len()).expect("lm fits u32").to_be_bytes());
    out.extend_from_slice(&lm_section);
    out
}

#[test]
fn psd_importer_reconstructs_hierarchy_independence_and_tags() {
    let psd = build_synthetic_psd(
        400,
        800,
        &[
            ("Body", true, 255, (50, 200, 350, 750), None),
            ("+Left Arm", true, 255, (300, 300, 390, 650), None),
            ("</Layer group>", true, 255, (0, 0, 0, 0), Some(3)),
            ("+Left Pupil", true, 255, (210, 120, 240, 150), None),
            ("Neutral Mouth", true, 255, (160, 200, 240, 230), None),
            ("Head", true, 255, (100, 40, 300, 260), Some(1)),
        ],
    );

    let imported = import_bytes("SyntheticHero", &psd).expect("valid synthetic PSD");
    assert_eq!(imported.canvas_size, Vec2::new(400.0, 800.0));
    assert_eq!(imported.puppet.name, "SyntheticHero");
    assert_eq!(imported.puppet.root.children.len(), 3);

    let head = &imported.puppet.root.children[0];
    assert_eq!(head.name, "Head");
    assert!(head.tags.contains(&PartTag::Head));
    assert_eq!(head.children.len(), 2);

    let mouth = &head.children[0];
    assert_eq!(mouth.name, "Neutral Mouth");
    assert!(mouth.tags.contains(&PartTag::NeutralMouth));
    assert!(mouth.tags.contains(&PartTag::Mouth));

    let pupil = &head.children[1];
    assert_eq!(pupil.name, "Left Pupil");
    assert!(pupil.independent);
    assert!(pupil.tags.contains(&PartTag::LeftPupil));

    let arm = &imported.puppet.root.children[1];
    assert_eq!(arm.name, "Left Arm");
    assert!(arm.independent);
    assert!(arm.tags.contains(&PartTag::LeftArm));

    let body = &imported.puppet.root.children[2];
    assert_eq!(body.name, "Body");
    assert!(body.tags.contains(&PartTag::Torso));
}

#[test]
fn svg_importer_reconstructs_nested_groups_and_tags() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 900">
        <g id="Head">
            <g id="+Left Pupil" opacity="0.9"/>
            <g id="Neutral Mouth" display="none"/>
        </g>
        <g id="+Right Arm"/>
    </svg>"#;

    let imported = import_bytes("VectorHero", svg).expect("valid synthetic SVG");
    assert_eq!(imported.canvas_size, Vec2::new(600.0, 900.0));
    assert_eq!(imported.puppet.root.children.len(), 2);

    let head = &imported.puppet.root.children[0];
    assert_eq!(head.name, "Head");
    assert!(head.tags.contains(&PartTag::Head));
    assert_eq!(head.children.len(), 2);
    assert!(head.children[0].independent);
    assert!(head.children[0].tags.contains(&PartTag::LeftPupil));
    assert!(!head.children[1].visible);
    assert!(head.children[1].tags.contains(&PartTag::NeutralMouth));
}

#[test]
fn psd_importer_decodes_packbits_rle_rgba_layer_pixels() {
    // 2x2 solid red (220, 40, 60, 255) layer encoded with PackBits RLE (compression = 1)
    let mut out = Vec::new();
    out.extend_from_slice(b"8BPS");
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&[0u8; 6]);
    out.extend_from_slice(&4u16.to_be_bytes());
    out.extend_from_slice(&2u32.to_be_bytes());
    out.extend_from_slice(&2u32.to_be_bytes());
    out.extend_from_slice(&8u16.to_be_bytes());
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());

    let mut ch_data = Vec::new();
    let channels: [(i16, u8); 4] = [(-1, 255), (0, 220), (1, 40), (2, 60)];
    let mut ch_blobs = Vec::new();
    for &(_, val) in &channels {
        let mut blob = Vec::new();
        blob.extend_from_slice(&1u16.to_be_bytes()); // PackBits RLE
        blob.extend_from_slice(&2u16.to_be_bytes()); // row 0 len = 2 bytes (-1, val)
        blob.extend_from_slice(&2u16.to_be_bytes()); // row 1 len = 2 bytes (-1, val)
        blob.extend_from_slice(&[0xFF, val, 0xFF, val]);
        ch_blobs.push(blob);
    }

    let mut layer_info = Vec::new();
    layer_info.extend_from_slice(&1i16.to_be_bytes());
    layer_info.extend_from_slice(&0i32.to_be_bytes()); // top
    layer_info.extend_from_slice(&0i32.to_be_bytes()); // left
    layer_info.extend_from_slice(&2i32.to_be_bytes()); // bottom
    layer_info.extend_from_slice(&2i32.to_be_bytes()); // right
    layer_info.extend_from_slice(&4u16.to_be_bytes());
    for (idx, &(ch_id, _)) in channels.iter().enumerate() {
        layer_info.extend_from_slice(&ch_id.to_be_bytes());
        layer_info.extend_from_slice(&(ch_blobs[idx].len() as u32).to_be_bytes());
        ch_data.extend_from_slice(&ch_blobs[idx]);
    }
    layer_info.extend_from_slice(b"8BIMnorm");
    layer_info.extend_from_slice(&[255, 0, 0, 0]);
    let mut extra = Vec::new();
    extra.extend_from_slice(&0u32.to_be_bytes());
    extra.extend_from_slice(&0u32.to_be_bytes());
    extra.extend_from_slice(&[4, b'H', b'e', b'a', b'd', 0, 0, 0]);
    layer_info.extend_from_slice(&(extra.len() as u32).to_be_bytes());
    layer_info.extend_from_slice(&extra);
    layer_info.extend_from_slice(&ch_data);

    let mut lm = Vec::new();
    lm.extend_from_slice(&(layer_info.len() as u32).to_be_bytes());
    lm.extend_from_slice(&layer_info);
    out.extend_from_slice(&(lm.len() as u32).to_be_bytes());
    out.extend_from_slice(&lm);

    let imported = import_psd_bytes("RasterHero", &out).expect("valid PackBits PSD");
    let head = &imported.puppet.root.children[0];
    let pix = head.pixels.as_ref().expect("decoded RGBA pixels");
    assert_eq!((pix.width, pix.height), (2, 2));
    assert_eq!(&pix.rgba[0..4], &[220, 40, 60, 255]);
    assert_eq!(&pix.rgba[12..16], &[220, 40, 60, 255]);
}

#[test]
fn unsupported_and_truncated_inputs_return_errors_without_panicking() {
    assert!(import_bytes("Bad", b"NOT_A_SUPPORTED_FORMAT").is_err());
    assert!(import_psd_bytes("Truncated", b"8BPS\x00\x01").is_err());
    assert!(import_svg_bytes("NotSvg", b"<html></html>").is_err());
}
