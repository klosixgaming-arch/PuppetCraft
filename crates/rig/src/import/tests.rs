use std::io::Write;

use flate2::Compression;
use flate2::write::{DeflateEncoder, GzEncoder};

use super::*;
use crate::{PartTag, WarpMode};

type SyntheticLayer<'a> = (&'a str, bool, u8, (i32, i32, i32, i32), Option<u32>);

fn build_synthetic_psd(width: u32, height: u32, layers: &[SyntheticLayer<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    // Header
    out.extend_from_slice(b"8BPS");
    out.extend_from_slice(&1u16.to_be_bytes()); // version
    out.extend_from_slice(&[0u8; 6]); // reserved
    out.extend_from_slice(&4u16.to_be_bytes()); // channels
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&8u16.to_be_bytes()); // depth
    out.extend_from_slice(&3u16.to_be_bytes()); // RGB

    // Color mode data (empty)
    out.extend_from_slice(&0u32.to_be_bytes());
    // Image resources (empty)
    out.extend_from_slice(&0u32.to_be_bytes());

    // Build layer info body
    let mut layer_info = Vec::new();
    let count = i16::try_from(layers.len()).expect("layer count fits i16");
    layer_info.extend_from_slice(&count.to_be_bytes());

    for &(name, visible, opacity, (left, top, right, bottom), lsct) in layers {
        layer_info.extend_from_slice(&top.to_be_bytes());
        layer_info.extend_from_slice(&left.to_be_bytes());
        layer_info.extend_from_slice(&bottom.to_be_bytes());
        layer_info.extend_from_slice(&right.to_be_bytes());
        layer_info.extend_from_slice(&0u16.to_be_bytes()); // 0 channels
        layer_info.extend_from_slice(b"8BIM");
        layer_info.extend_from_slice(b"norm");
        layer_info.push(opacity);
        layer_info.push(0); // clipping
        layer_info.push(if visible { 0 } else { 0x02 }); // flags
        layer_info.push(0); // filler

        let mut extra = Vec::new();
        extra.extend_from_slice(&0u32.to_be_bytes()); // mask len
        extra.extend_from_slice(&0u32.to_be_bytes()); // blending len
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

fn build_synthetic_zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cd = Vec::new();

    for &(name, raw_data, deflate) in files {
        let local_offset = u32::try_from(out.len()).expect("offset fits u32");
        let (method, payload) = if deflate {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
            enc.write_all(raw_data).unwrap();
            (8u16, enc.finish().unwrap())
        } else {
            (0u16, raw_data.to_vec())
        };

        let name_bytes = name.as_bytes();
        let name_len = u16::try_from(name_bytes.len()).unwrap();
        let comp_len = u32::try_from(payload.len()).unwrap();
        let uncomp_len = u32::try_from(raw_data.len()).unwrap();

        // Local file header
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes()); // version
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&0u32.to_le_bytes()); // crc (unused by reader)
        out.extend_from_slice(&comp_len.to_le_bytes());
        out.extend_from_slice(&uncomp_len.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&payload);

        // Central directory header
        cd.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        cd.extend_from_slice(&20u16.to_le_bytes()); // version made by
        cd.extend_from_slice(&20u16.to_le_bytes()); // version needed
        cd.extend_from_slice(&0u16.to_le_bytes()); // flags
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // time
        cd.extend_from_slice(&0u16.to_le_bytes()); // date
        cd.extend_from_slice(&0u32.to_le_bytes()); // crc
        cd.extend_from_slice(&comp_len.to_le_bytes());
        cd.extend_from_slice(&uncomp_len.to_le_bytes());
        cd.extend_from_slice(&name_len.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // extra len
        cd.extend_from_slice(&0u16.to_le_bytes()); // comment len
        cd.extend_from_slice(&0u16.to_le_bytes()); // disk
        cd.extend_from_slice(&0u16.to_le_bytes()); // internal attr
        cd.extend_from_slice(&0u32.to_le_bytes()); // external attr
        cd.extend_from_slice(&local_offset.to_le_bytes());
        cd.extend_from_slice(name_bytes);
    }

    let cd_offset = u32::try_from(out.len()).unwrap();
    let cd_size = u32::try_from(cd.len()).unwrap();
    let count = u16::try_from(files.len()).unwrap();
    out.extend_from_slice(&cd);

    // End of central directory
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    out
}

fn build_rope_record(lua_text: &str) -> Vec<u8> {
    let mut rec = Vec::new();
    rec.extend_from_slice(b"Rope10LM");
    rec.extend_from_slice(&[0u8; 16]); // mock header bytes
    let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
    gz.write_all(lua_text.as_bytes()).unwrap();
    rec.extend_from_slice(&gz.finish().unwrap());
    rec
}

#[test]
fn psd_importer_reconstructs_hierarchy_independence_and_tags() {
    // Bottom-to-top PSD order:
    //   Body
    //   +Left Arm
    //   </Layer group> (divider 3)
    //     +Left Pupil
    //     Neutral Mouth
    //   Head (divider 1)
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
fn puppet_archive_merges_handles_mesh_options_and_swap_sets() {
    let psd = build_synthetic_psd(300, 600, &[("+Left Arm", true, 255, (200, 220, 290, 500), None), ("Body", true, 255, (50, 180, 250, 580), None)]);

    let archive_info = r#"{
        iVersion = 1,
        rootPuppetPPath = "/ProjectItems/ArchiveHero",
    }"#;

    let root_blob = r#"Puppet{
        _isRootInPuppetFile = true,
        _originatingSkinPPath0 = PPath{ p = "/ProjectItems/ArchiveHero.psd" },
        _tOptions = {
            causewayWidth = 2,
            expansion = 3,
            minTriangleAreaHint = 6,
            warpWith = "auto",
        },
        _oTriggerCollection = TriggerCollection{
            _idaTriggerGroups = IDArray_001{
                _aIDArray = {
                    {
                        id = "Tg1-Views",
                        v = TriggerGroup{
                            _bAllowMultipleLatches = false,
                            _defaultTriggerID = "Tr1-Front",
                            _idaTriggers = IDArray_001{
                                _aIDArray = {
                                    {
                                        id = "Tr1-Front",
                                        v = Trigger{
                                            _sUiName = "Front",
                                            _triggerKey = "1",
                                            _triggerLatch = 1,
                                        },
                                    },
                                },
                            },
                        },
                    },
                },
            },
        },
        _tTaggedLocations = { origin = { 0, 0 } },
    }"#;

    let arm_blob = r#"Puppet{
        _isRootInPuppetFile = false,
        _originatingSkinPPath0 = PPath{ p = "/ProjectItems/ArchiveHero.psd/+Left Arm" },
        _origin = Handle{
            _sName = "Left Shoulder",
            _locationTag = LocationTag{ name_ = "origin" },
            _tTags = {},
            _aChildren = {
                Handle{
                    _sName = "Left Hand Drag",
                    _locationTag = LocationTag{ name_ = "Draggable" },
                    _tTags = {
                        ["Rig.Dragger.Draggable"] = true,
                        ["Rig.Walk.LeftWrist"] = true,
                    },
                    _aChildren = {},
                },
            },
        },
        _tTaggedLocations = {
            origin = { 0, 0 },
            Draggable = { -12.5, 140.0 },
        },
    }"#;

    let mut rope = build_rope_record(root_blob);
    rope.extend_from_slice(&build_rope_record(arm_blob));

    let zip = build_synthetic_zip(&[
        ("_archive_info", archive_info.as_bytes(), false),
        ("Ch Media/Gathered Media/ArchiveHero.psd", &psd, true),
        ("Ch Data/repo.noindex/projectdata.rope", &rope, true),
    ]);

    let imported = import_bytes("Fallback", &zip).expect("valid synthetic .puppet archive");
    assert_eq!(imported.puppet.name, "ArchiveHero");
    assert_eq!(imported.puppet.mesh_options.warp_mode, WarpMode::Auto);
    assert!((imported.puppet.mesh_options.expansion - 3.0).abs() < 1e-4);
    assert_eq!(imported.puppet.swap_sets.len(), 1);
    assert_eq!(imported.puppet.swap_sets[0].triggers.len(), 1);
    assert_eq!(imported.puppet.swap_sets[0].triggers[0].key.as_deref(), Some("1"));

    let arm = imported.puppet.root.children.iter().find(|c| c.name == "Left Arm").expect("arm layer");
    assert_eq!(arm.pins.len(), 1);
    assert_eq!(arm.pins[0].name, "Left Hand Drag");
    assert!(arm.pins[0].draggable);
    assert!(arm.pins[0].tags.contains(&PartTag::LeftWrist));
    assert_eq!(arm.pins[0].position, Vec2::new(-12.5, 140.0));
}

#[test]
fn png_importer_decodes_rgba_and_creates_tagged_layer() {
    let mut img = image::RgbaImage::new(16, 12);
    img.put_pixel(0, 0, image::Rgba([255, 40, 20, 255]));
    let mut png_bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png).unwrap();

    let imported = import_bytes("+Left Arm", &png_bytes).expect("valid synthetic PNG");
    assert_eq!(imported.canvas_size, Vec2::new(16.0, 12.0));
    assert_eq!(imported.puppet.name, "Left Arm");
    let layer = &imported.puppet.root.children[0];
    assert!(layer.independent);
    assert!(layer.tags.contains(&PartTag::LeftArm));

    let raster = imported.raster.expect("decoded RGBA buffer");
    assert_eq!((raster.width, raster.height), (16, 12));
    assert_eq!(raster.rgba.len(), 16 * 12 * 4);
    assert_eq!(&raster.rgba[0..4], &[255, 40, 20, 255]);
}

#[test]
fn jpeg_importer_decodes_rgb_to_rgba_puppet() {
    let mut img = image::RgbImage::new(8, 8);
    for p in img.pixels_mut() {
        *p = image::Rgb([10, 120, 240]);
    }
    let mut jpg_bytes = Vec::new();
    image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut jpg_bytes), image::ImageFormat::Jpeg).unwrap();

    let imported = import_bytes("Head", &jpg_bytes).expect("valid synthetic JPEG");
    assert_eq!(imported.canvas_size, Vec2::new(8.0, 8.0));
    assert!(imported.puppet.root.children[0].tags.contains(&PartTag::Head));
    let raster = imported.raster.expect("decoded RGBA buffer");
    assert_eq!((raster.width, raster.height), (8, 8));
    assert_eq!(raster.rgba[3], 255); // opaque alpha
}

#[test]
fn unknown_bytes_return_unsupported_format() {
    let err = import_bytes("Bad", b"not-a-puppet-file").unwrap_err();
    assert!(matches!(err, ImportError::UnsupportedFormat));
}
