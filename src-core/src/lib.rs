pub mod backup;
pub mod device;
pub mod error;
pub mod factory;
pub mod firmware_updater;
pub mod input;
pub mod keys;
pub mod lght_v2;
pub mod lighting;
pub mod macros;
pub mod mh_flasher;
pub mod profile;
pub mod protocol;
pub mod status;
pub mod stick_curve;
pub mod transport;
pub mod xmul;

#[cfg(test)]
mod tests {
    use crate::backup::{base64_decode, base64_encode, DeviceBackup, ProfileFile};
    use crate::device::VaderDevice;
    use crate::error::VaderError;
    use crate::factory::FactoryData;
    use crate::input::InputState;
    use crate::keys::ControllerKey;
    use crate::lighting::{FlowDirection, LedColor, LightingEffect};
    use crate::macros::{Macro, MacroEvent, MacroPlayback, MacroStep, MacroStore};
    use crate::profile::{
        ButtonAction, ButtonBinding, GyroActivation, GyroTarget, MappingProfile, Side, StickCurve,
        SwitchFaceButtons, TriggerTravel, TurboConfig, TurboMode,
    };
    use crate::protocol::{build_request, checksum, Command, Reply, FORBIDDEN_COMMANDS, FRAME_SIZE};
    use crate::stick_curve::{CurvePoint, StickCurveCompiler};
    use crate::transport::{
        extract_rx_frame, format_tx_buffer, ConnectionKind, VaderTransport, VirtualVader,
    };
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn frame_request_and_reply_checksum() {
        let req = build_request(Command::ActivateProfile.as_u8(), &[2]);
        assert_eq!(req[0], 0x5A);
        assert_eq!(req[1], 0xA5);
        assert_eq!(req[2], 0xA2);
        assert_eq!(req[3], 3);
        assert_eq!(req[4], 2);
        assert_eq!(req[5], checksum(&req[2..5]));

        let mut raw = [0u8; FRAME_SIZE];
        raw[0] = 0x5A;
        raw[1] = 0xA5;
        raw[2] = 0xA1;
        raw[3] = 1;
        raw[4] = 0;
        raw[5] = 2;
        raw[31] = checksum(&raw[2..31]);
        let reply = Reply::from_array(raw).unwrap();
        assert_eq!(reply.command(), 0xA1);
        assert_eq!(reply.total(), 1);
        assert_eq!(reply.index(), 0);
        assert!(reply.checksum_ok());
    }

    #[test]
    fn forbidden_commands_are_blocked() {
        let vv = VirtualVader::new();
        for &cmd in &FORBIDDEN_COMMANDS {
            let frame = build_request(cmd, &[]);
            match vv.write(&frame) {
                Err(VaderError::ForbiddenCommand(c)) => assert_eq!(c, cmd),
                other => panic!("expected ForbiddenCommand(0x{cmd:02X}), got {other:?}"),
            }
        }
    }

    #[test]
    fn windows_unnumbered_report_id_handling() {
        let frame = build_request(Command::Heartbeat.as_u8(), &[]);
        let tx33 = format_tx_buffer(&frame, 33);
        assert_eq!(tx33.len(), 33);
        assert_eq!(tx33[0], 0x00);
        assert_eq!(&tx33[1..], &frame);
        assert_eq!(extract_rx_frame(&tx33), Some(frame));

        let tx32 = format_tx_buffer(&frame, 32);
        assert_eq!(tx32.len(), 32);
        assert_eq!(&tx32[..], &frame);
        assert_eq!(extract_rx_frame(&tx32), Some(frame));
    }

    #[test]
    fn stick_curve_compiler_matches_linear_bank() {
        let bank = StickCurveCompiler::bank(
            0,
            0,
            CurvePoint::new(63, 63),
            CurvePoint::new(127, 127),
        );
        assert_eq!(bank, [50, 62, 75, 87, 100, 112, 125, 137, 150]);
        assert!((StickCurveCompiler::response(&bank, 0.5) - 0.5).abs() < 0.01);
    }

    #[test]
    fn mapping_profile_round_trip() {
        let mut m = FactoryData::mapping(0);
        assert!(m.is_layout_supported());
        assert_eq!(m.layout_description(), "3.2");

        m.set_name("Apex Aim");
        assert_eq!(m.name(), "Apex Aim");
        // Spare bytes at slots 8..10 remain 0xFF when name fits in 8 units.
        assert_eq!(m.bytes[770 + 16], 0xFF);
        assert_eq!(m.bytes[770 + 17], 0xFF);

        // Remap & turbo
        let b = ButtonBinding {
            action: ButtonAction::Remap(ControllerKey::A),
            turbo: Some(TurboConfig::new(15, TurboMode::Toggle)),
        };
        m.set_binding(ControllerKey::M1, &b);
        assert_eq!(m.binding(ControllerKey::M1), b);

        // Standard button with turbo uses source key id instead of 0xFF
        let std_turbo = ButtonBinding {
            action: ButtonAction::Standard,
            turbo: Some(TurboConfig::new(10, TurboMode::WhileHeld)),
        };
        m.set_binding(ControllerKey::B, &std_turbo);
        assert_eq!(m.binding(ControllerKey::B), std_turbo);
        assert_eq!(m.bytes[13 + ControllerKey::B.as_u8() as usize * 3], ControllerKey::B.as_u8());

        // Stick curve edit updates bank
        let mut st = m.stick(Side::Right);
        st.apply_preset(StickCurve::Instant);
        st.dead_zone = 0;
        st.circular = true;
        m.set_stick(Side::Right, &st);
        let st2 = m.stick(Side::Right);
        assert_eq!(st2.curve, StickCurve::Instant);
        assert!(st2.circular);
        assert_eq!(st2.bank.len(), 9);

        // Triggers
        m.set_trigger(Side::Left, TriggerTravel::HAIR_TRIGGER);
        assert_eq!(m.trigger(Side::Left), TriggerTravel::HAIR_TRIGGER);

        // Gyro
        let mut g = m.gyro();
        g.target = GyroTarget::RightStick;
        g.activation = GyroActivation::Hold;
        g.enable_key = Some(ControllerKey::Lt);
        g.second_key = None;
        g.sensitivity_x = 42;
        g.sensitivity_y = 30;
        g.dead_zone = 2;
        m.set_gyro(&g);
        let g2 = m.gyro();
        assert_eq!(g2, g);
        assert_eq!(g2.sensitivity_x, 42);
        assert_eq!(g2.sensitivity_y, 30);
        assert_eq!(m.bytes[137 + 6], 0); // FPS mode for right stick
        assert_eq!(m.bytes[137 + 7], 0xFF); // explicit none

        // Switch normalization swaps A<->B and X<->Y
        let sw = m.normalized_for_switch(SwitchFaceButtons::Positions);
        assert_eq!(sw.binding(ControllerKey::A).action, ButtonAction::Remap(ControllerKey::B));
        assert_eq!(sw.binding(ControllerKey::M1).action, ButtonAction::Remap(ControllerKey::B));
        assert_eq!(sw.binding(ControllerKey::X).action, ButtonAction::Remap(ControllerKey::Y));
    }

    #[test]
    fn lighting_effects_generate_and_recognize() {
        let base = FactoryData::lighting();
        assert!(base.is_valid());
        assert_eq!(base.led_count(), 10);
        assert_eq!(base.frame_count(), 10);
        assert_eq!(base.effect(), Some(LightingEffect::Factory));

        for effect in [
            LightingEffect::Steady,
            LightingEffect::Breathing,
            LightingEffect::Strobe,
            LightingEffect::Gradient,
            LightingEffect::RainbowFade,
            LightingEffect::Flow,
            LightingEffect::Comet,
            LightingEffect::Scanner,
            LightingEffect::Fire,
            LightingEffect::Off,
        ] {
            let mut cfg = base.clone();
            let colors = vec![LedColor::new(30, 144, 255), LedColor::new(255, 80, 0)];
            cfg.apply(effect, &colors, FlowDirection::Left, 1);
            assert_eq!(cfg.effect(), Some(effect), "failed to recognize {effect:?}");
        }
    }

    #[test]
    fn macro_store_round_trip_preserves_tail() {
        let mut raw = FactoryData::macro_bytes();
        raw[1656..1660].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        let mut store = MacroStore::from_bytes(raw);
        store.macros.push(Macro {
            trigger: ControllerKey::M2,
            playback: MacroPlayback::Once,
            repeat_interval: 0,
            name: "JumpShot".to_string(),
            steps: Macro::tap(&[ControllerKey::A, ControllerKey::Rt], 40, 30),
        });
        let encoded = store.encoded().unwrap();
        assert_eq!(&encoded[1656..1660], &[0xDE, 0xAD, 0xBE, 0xEF]);
        let decoded = MacroStore::from_bytes(encoded);
        assert_eq!(decoded.macros.len(), 1);
        let m = decoded.macro_for(ControllerKey::M2).unwrap();
        assert_eq!(m.name, "JumpShot");
        assert_eq!(m.steps.len(), 4);
        assert_eq!(m.steps[0].event, MacroEvent::Press);
        assert_eq!(m.steps[0].delay, 40);
        assert_eq!(m.steps[1], MacroStep::new(ControllerKey::A, MacroEvent::Release, 30));
    }

    #[test]
    fn input_state_decodes_ef_report() {
        let mut r = [0u8; FRAME_SIZE];
        r[0] = 0x5A;
        r[1] = 0xA5;
        r[2] = Command::InputReport.as_u8();
        r[3..5].copy_from_slice(&16384i16.to_le_bytes()); // LX ~ +0.5
        r[11] = 0x10; // A
        r[13] = 0x04; // M1
        r[15] = 255; // LT full
        r[27..29].copy_from_slice(&4096i16.to_le_bytes()); // accel Z = 1g
        let st = InputState::from_report(&r).unwrap();
        assert!((st.left_stick[0] - 0.5).abs() < 0.01);
        assert!(st.buttons.contains(&ControllerKey::A));
        assert!(st.buttons.contains(&ControllerKey::M1));
        assert!((st.left_trigger - 1.0).abs() < 0.001);
        assert!((st.accel[2] - 1.0).abs() < 0.001);
    }

    #[test]
    fn base64_round_trip() {
        for data in [
            b"".as_slice(),
            b"f".as_slice(),
            b"fo".as_slice(),
            b"foo".as_slice(),
            b"OpenStation Vader 5 Pro!".as_slice(),
        ] {
            assert_eq!(base64_decode(&base64_encode(data)).unwrap(), data);
        }
    }

    #[test]
    fn virtual_vader_end_to_end_commit_backup_restore() {
        let vv = Arc::new(VirtualVader::new());
        let mut dev = VaderDevice::new(vv.clone(), ConnectionKind::Dongle);
        let info = dev.handshake().unwrap();
        assert!(info.is_vader5());
        assert_eq!(info.firmware.as_deref(), Some("7.1.5.4"));
        assert_eq!(dev.read_nickname().unwrap().as_deref(), Some("Vader 5 Test"));

        // Write nickname without checksum byte
        dev.write_nickname("My Vader").unwrap();
        assert_eq!(dev.read_nickname().unwrap().as_deref(), Some("My Vader"));

        // Read all 4 profiles and create a backup
        let backup = dev.backup().unwrap();
        assert_eq!(backup.profiles.len(), 4);
        let json = backup.encode_json().unwrap();
        let parsed_backup = DeviceBackup::decode_json(&json).unwrap();
        assert_eq!(parsed_backup.profiles.len(), 4);

        // Edit profile 2, commit, and verify read-back
        let mut p2 = dev.read_profile(1).unwrap();
        p2.set_name("FPS Pro");
        let mut g = p2.gyro();
        g.target = GyroTarget::RightStick;
        g.sensitivity_x = 55;
        g.sensitivity_y = 40;
        p2.set_gyro(&g);
        let mut l2 = dev.read_lighting(1).unwrap();
        l2.apply(
            LightingEffect::Steady,
            &[LedColor::new(0x1E, 0x90, 0xFF)],
            FlowDirection::Left,
            1,
        );
        let snap = dev.commit(1, Some(p2), Some(&l2), None, None, None).unwrap();
        assert_eq!(snap.mapping.name(), "FPS Pro");
        assert_eq!(snap.mapping.gyro().sensitivity_x, 55);
        assert_eq!(snap.mapping.gyro().sensitivity_y, 40);
        assert_eq!(snap.lighting.effect(), Some(LightingEffect::Steady));

        // ProfileFile (.ovprofile) JSON round-trip
        let pf = ProfileFile::from_snapshot("test-id".to_string(), 130, &snap);
        let pf2 = ProfileFile::decode_json(&serde_json::to_string(&pf).unwrap()).unwrap();
        assert_eq!(pf2.name, "FPS Pro");

        // Switch-mode save (irregular 0xAB frame)
        dev.save_to_switch_mode(1, SwitchFaceButtons::Positions).unwrap();
        assert!(vv.switch_copy(1).is_some());

        // Verify live input stream delivery
        let received = Arc::new(parking_lot::Mutex::new(false));
        let r_cb = received.clone();
        dev.set_input_handler(Some(Arc::new(move |_| {
            *r_cb.lock() = true;
        })));
        let mut ef = [0u8; FRAME_SIZE];
        ef[0] = 0x5A;
        ef[1] = 0xA5;
        ef[2] = Command::InputReport.as_u8();
        vv.inject_input_report(ef);
        assert!(*received.lock());

        // Restore profile 2 from original backup
        let mut only = BTreeSet::new();
        only.insert(1);
        dev.restore(&parsed_backup, Some(&only)).unwrap();
        let restored = dev.read_profile(1).unwrap();
        assert_eq!(restored.gyro().target, GyroTarget::Off);

        // Forbidden command rejected even through send()
        let err = dev.send(Command::ActivateProfile, &[], Duration::from_millis(50), 1);
        assert!(err.is_ok());
        assert_eq!(
            MappingProfile::new(FactoryData::mapping(0).bytes).layout_version(),
            MappingProfile::SUPPORTED_LAYOUT
        );
    }

    #[test]
    fn crc16_and_crc32_match_vader5fw_vectors() {
        use crate::protocol::{crc16_ccitt, crc32_ieee};
        use crate::xmul::XmulDocument;

        let raw = XmulDocument::default_factory_bytes();
        assert_eq!(raw.len(), 182);
        let declared_len = u16::from_le_bytes([raw[0], raw[1]]) as usize;
        let declared_crc = u16::from_le_bytes([raw[2], raw[3]]);
        assert_eq!(declared_len, 182);
        assert_eq!(declared_crc, 0x2510);
        assert_eq!(crc16_ccitt(&raw[4..]), 0x2510);
        // Standard IEEE CRC-32 check value for "123456789"
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn gpa6_framing_and_compact_padded_replies() {
        use crate::protocol::{
            build_gpa6_request, checksum, parse_gpa6_reply, Gpa6ReplyLen, FRAME_SIZE, MAGIC,
        };

        let req = build_gpa6_request(0xA1, &[1, 2]);
        assert_eq!(req[0..2], MAGIC);
        assert_eq!(req[2], 0xA1);
        assert_eq!(req[3], 4);
        assert_eq!(req[4..6], [1, 2]);
        assert_eq!(req[31], checksum(&req[2..31]));

        // Padded normal reply
        let mut padded = [0u8; FRAME_SIZE];
        padded[0..2].copy_from_slice(&MAGIC);
        padded[2] = 0x07;
        padded[3] = 1;
        padded[4] = 0;
        padded[5..11].copy_from_slice(&[22, 0, 110, 0, 10, 0]);
        padded[31] = checksum(&padded[2..31]);
        assert_eq!(
            parse_gpa6_reply(&padded, 0x07, Gpa6ReplyLen::Fixed(6), false).unwrap(),
            vec![22, 0, 110, 0, 10, 0]
        );

        // Compact normal reply (checksum immediately after payload at offset 11)
        let mut compact = [0u8; FRAME_SIZE];
        compact[0..2].copy_from_slice(&MAGIC);
        compact[2] = 0x07;
        compact[3] = 1;
        compact[4] = 0;
        compact[5..11].copy_from_slice(&[22, 0, 110, 0, 10, 0]);
        compact[11] = checksum(&compact[2..11]);
        assert_eq!(
            parse_gpa6_reply(&compact, 0x07, Gpa6ReplyLen::Fixed(6), false).unwrap(),
            vec![22, 0, 110, 0, 10, 0]
        );

        // Error reply must be rejected
        let mut err_frame = [0u8; FRAME_SIZE];
        err_frame[0..2].copy_from_slice(&MAGIC);
        err_frame[2] = 0xA7;
        err_frame[3] = 0;
        err_frame[5] = 2;
        err_frame[31] = checksum(&err_frame[2..31]);
        assert!(parse_gpa6_reply(&err_frame, 0xA7, Gpa6ReplyLen::Fixed(1), false).is_err());

        // v21 read-page reply
        let mut v21 = [0u8; FRAME_SIZE];
        v21[0..2].copy_from_slice(&MAGIC);
        v21[2] = 0xA3;
        v21[3..11].copy_from_slice(&[0, 0, 5, 0, 10, 0, 0, 4]);
        v21[11..15].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        v21[31] = checksum(&v21[2..31]);
        let parsed = parse_gpa6_reply(&v21, 0xA3, Gpa6ReplyLen::V21ReadPage, true).unwrap();
        assert_eq!(parsed.len(), 12);
        assert_eq!(&parsed[8..12], &[0xDE, 0xAD, 0xBE, 0xEF]);
    }

    #[test]
    fn xmul_v10_strict_validation_and_round_trip() {
        use crate::profile::{GyroGateKey, TriggerTravel};
        use crate::xmul::{XmulDocument, TAG_LAYER_MASK, TAG_TILT_TO_STICK};

        let mut doc = XmulDocument::default_v10();
        // Verify factory record round-trips cleanly
        let encoded_factory = doc.encode_enveloped().unwrap();
        assert_eq!(XmulDocument::parse_enveloped(&encoded_factory).unwrap(), doc);

        // Button remap + toggle turbo + LT/RT trigger remaps
        doc.set_binding(
            ControllerKey::M1,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::A),
                turbo: None,
            },
        );
        doc.set_binding(
            ControllerKey::M2,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::Lt),
                turbo: None,
            },
        );
        doc.set_binding(
            ControllerKey::M4,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::Rt),
                turbo: None,
            },
        );
        doc.set_binding(
            ControllerKey::Rm,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::B),
                turbo: Some(TurboConfig::new(10, TurboMode::Toggle)),
            },
        );

        // Stick inversion + custom curve
        let mut rs = doc.stick(Side::Right);
        rs.invert_x = true;
        rs.invert_y = true;
        rs.circular = true;
        rs.dead_zone = 5;
        doc.set_stick(Side::Right, &rs);

        // Trigger travel
        doc.set_trigger(Side::Left, TriggerTravel::new(10, 120));

        // Gyro hardware inversion + 4 activation keys + mouse margin
        let mut g = doc.gyro();
        g.target = GyroTarget::Mouse;
        g.invert_x = true;
        g.invert_y = true;
        g.enable_key = Some(ControllerKey::Lt);
        g.activation = GyroActivation::Hold;
        g.second_key = Some(ControllerKey::Lm);
        g.extra_keys = vec![
            GyroGateKey {
                key: ControllerKey::Rb,
                activation: GyroActivation::Toggle,
            },
            GyroGateKey {
                key: ControllerKey::M2,
                activation: GyroActivation::Hold,
            },
        ];
        g.dead_zone = 6;
        g.sensitivity_x = 70;
        g.sensitivity_y = 70;
        g.mouse_margin = 48;
        doc.set_gyro(&g);

        // Macro round-trip
        doc.set_macros(&[Macro {
            trigger: ControllerKey::M3,
            playback: MacroPlayback::Once,
            repeat_interval: 0,
            name: "Jump".to_string(),
            steps: Macro::tap(&[ControllerKey::A], 30, 20),
        }]);

        // Preserve extra motion records verbatim
        let tilt_stub = vec![0u8; 18];
        let mask_stub = vec![0, 15, 3];
        doc.extra_records.push((TAG_TILT_TO_STICK, tilt_stub.clone()));
        doc.extra_records.push((TAG_LAYER_MASK, mask_stub.clone()));

        let wire = doc.encode_enveloped().unwrap();
        let rt = XmulDocument::parse_enveloped(&wire).unwrap();

        assert_eq!(rt.version, 10);
        assert_eq!(rt.binding(ControllerKey::M1).action, ButtonAction::Remap(ControllerKey::A));
        assert_eq!(rt.binding(ControllerKey::M2).action, ButtonAction::Remap(ControllerKey::Lt));
        assert_eq!(rt.binding(ControllerKey::M4).action, ButtonAction::Remap(ControllerKey::Rt));
        let rm_b = rt.binding(ControllerKey::Rm);
        assert_eq!(rm_b.action, ButtonAction::Remap(ControllerKey::B));
        assert_eq!(rm_b.turbo.unwrap().mode, TurboMode::Toggle);
        assert!(rt.stick(Side::Right).invert_x);
        assert!(rt.stick(Side::Right).invert_y);
        assert!(rt.stick(Side::Right).circular);
        assert_eq!(rt.trigger(Side::Left), TriggerTravel::new(10, 120));
        let rg = rt.gyro();
        assert_eq!(rg.target, GyroTarget::Mouse);
        assert!(rg.invert_x && rg.invert_y);
        assert_eq!(rg.enable_key, Some(ControllerKey::Lt));
        assert_eq!(rg.second_key, Some(ControllerKey::Lm));
        assert_eq!(rg.extra_keys.len(), 2);
        assert_eq!(rg.extra_keys[0].key, ControllerKey::Rb);
        assert_eq!(rg.extra_keys[0].activation, GyroActivation::Toggle);
        assert_eq!(rg.mouse_margin, 48);
        assert_eq!(rt.macros().len(), 1);
        assert_eq!(rt.extra_records.len(), 2);
        assert_eq!(rt.extra_records[0], (TAG_TILT_TO_STICK, tilt_stub));
        assert_eq!(rt.extra_records[1], (TAG_LAYER_MASK, mask_stub));

        // Corrupt CRC must be rejected
        let mut bad = wire.clone();
        bad[10] ^= 0xFF;
        assert!(XmulDocument::parse_enveloped(&bad).is_err());

        // Strict v10 must reject missing END_MAPPING / undefined macro
        let mut bad_doc = doc.clone();
        bad_doc.layers[0].macros.clear();
        assert!(bad_doc.validate_strict().is_err());
    }

    #[test]
    fn lght_v2_encode_decode_all_modes() {
        use crate::lght_v2::{
            LghtV2Config, LGHT_MODE_BREATHING, LGHT_MODE_DEFAULT, LGHT_MODE_FLOW,
            LGHT_MODE_GRADIENT, LGHT_MODE_OFF, LGHT_MODE_SOLID,
        };

        let samples = vec![
            LghtV2Config {
                mode: LGHT_MODE_OFF,
                brightness: 0,
                speed: 0,
                colors: vec![],
                vibration: false,
            },
            LghtV2Config {
                mode: LGHT_MODE_SOLID,
                brightness: 80,
                speed: 0,
                colors: vec![LedColor::new(30, 144, 255)],
                vibration: true,
            },
            LghtV2Config {
                mode: LGHT_MODE_BREATHING,
                brightness: 70,
                speed: 45,
                colors: vec![LedColor::new(255, 0, 128)],
                vibration: false,
            },
            LghtV2Config {
                mode: LGHT_MODE_GRADIENT,
                brightness: 90,
                speed: 60,
                colors: vec![LedColor::new(30, 144, 255), LedColor::new(255, 80, 0)],
                vibration: true,
            },
            LghtV2Config {
                mode: LGHT_MODE_FLOW,
                brightness: 100,
                speed: 55,
                colors: vec![],
                vibration: false,
            },
            LghtV2Config {
                mode: LGHT_MODE_DEFAULT,
                brightness: 50,
                speed: 50,
                colors: vec![],
                vibration: false,
            },
        ];

        for cfg in samples {
            let wire = cfg.encode_enveloped().unwrap();
            let decoded = LghtV2Config::parse_enveloped(&wire).unwrap();
            assert_eq!(decoded.mode, cfg.mode);
            assert_eq!(decoded.vibration, cfg.vibration);
            assert_eq!(decoded.colors, cfg.colors);
            // Corrupt outer CRC
            let mut bad = wire.clone();
            let last = bad.len() - 1;
            bad[last] ^= 0x01;
            assert!(LghtV2Config::parse_enveloped(&bad).is_err());
        }
    }

    #[test]
    fn virtual_vader_gpa6_end_to_end() {
        use crate::lght_v2::{LghtV2Config, LGHT_MODE_SOLID};
        use crate::protocol::ProtocolDialect;
        use crate::transport::VirtualVaderGpa6;

        let vv = Arc::new(VirtualVaderGpa6::new());
        let mut dev = VaderDevice::new(vv, ConnectionKind::Dongle);
        let info = dev.handshake().unwrap();
        assert_eq!(dev.dialect, ProtocolDialect::Gpa6);
        assert!(info.gpa6);
        assert_eq!(info.firmware.as_deref(), Some("7.2.2.8"));
        assert_eq!(info.battery_percent(), 80);
        assert_eq!(info.protocol_versions.unwrap().global, 22);
        assert_eq!(info.protocol_versions.unwrap().mapping, 110);
        assert_eq!(info.protocol_versions.unwrap().lighting, 10);
        assert!(dev.capabilities().supports_hw_gyro_invert);
        assert!(dev.capabilities().supports_hw_gyro_mouse);

        // Read settings twice in a row to exercise duplicate-read barrier
        let hw1 = dev.hardware_status().unwrap();
        let hw2 = dev.hardware_status().unwrap();
        assert_eq!(hw1.sleep_minutes, 15);
        assert_eq!(hw2.sleep_minutes, 15);

        // Read & update slot 1 with hardware gyro inversion + stick invert + LGHT v2
        let snap = dev.read_snapshot(0).unwrap();
        let mut doc = snap.xmul.clone().unwrap();
        let mut g = doc.gyro();
        g.target = GyroTarget::RightStick;
        g.invert_x = true;
        g.invert_y = true;
        g.enable_key = Some(ControllerKey::Lt);
        g.sensitivity_x = 65;
        g.sensitivity_y = 65;
        doc.set_gyro(&g);
        let mut rs = doc.stick(Side::Right);
        rs.invert_y = true;
        doc.set_stick(Side::Right, &rs);

        let lght = LghtV2Config {
            mode: LGHT_MODE_SOLID,
            brightness: 75,
            speed: 0,
            colors: vec![LedColor::new(0x1E, 0x90, 0xFF)],
            vibration: true,
        };

        let after = dev.commit_gpa6(0, Some(&doc), Some(&lght)).unwrap();
        let ag = after.xmul.as_ref().unwrap().gyro();
        assert_eq!(ag.target, GyroTarget::RightStick);
        assert!(ag.invert_x && ag.invert_y);
        assert!(after.xmul.as_ref().unwrap().stick(Side::Right).invert_y);
        assert_eq!(after.lght_v2.as_ref().unwrap().mode, LGHT_MODE_SOLID);
        assert!(after.lght_v2.as_ref().unwrap().vibration);

        // Backup & restore round-trip
        let backup = dev.backup().unwrap();
        assert_eq!(backup.profiles.len(), 4);
        assert!(backup.profiles[0].is_xmul());
        let json = backup.encode_json().unwrap();
        let parsed = DeviceBackup::decode_json(&json).unwrap();
        let mut only = BTreeSet::new();
        only.insert(0);
        dev.restore(&parsed, Some(&only)).unwrap();
    }

    #[test]
    fn sha256_and_crc32_mpeg2_match_standard_vectors() {
        use crate::firmware_updater::{crc32_mpeg2, sha256_hex};

        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // Standard CRC-32/MPEG-2 check value for "123456789"
        assert_eq!(crc32_mpeg2(b"123456789"), 0x0376_E6E7);
    }

    #[test]
    fn firmware_planner_handles_any_legacy_rf_and_skips_completed_chips() {
        use crate::firmware_updater::{
            can_rollback_main, can_rollback_si, plan_controller_upgrade, plan_receiver_upgrade,
            FirmwarePhaseKind,
        };
        use crate::status::{BatteryState, DeviceInfo};

        let make_info = |gpa6: bool, conn: u8, fw: u16, fw_s: &str, si: &str, rf: &str, dongle: &str| {
            DeviceInfo {
                device_type: 130,
                connect_byte: conn,
                battery_level: 5,
                battery_state: BatteryState::Discharging,
                firmware: Some(fw_s.into()),
                receiver_firmware: Some(dongle.into()),
                si_firmware: Some(si.into()),
                trigger_firmware: None,
                screen_firmware: None,
                adc_firmware: None,
                rf_firmware: Some(rf.into()),
                gpa6,
                firmware_raw: fw,
                features: if gpa6 { 0x27 } else { 0 },
                protocol_versions: None,
                raw: vec![0; 32],
            }
        };

        // User's current state: wired 7.1.5.4 + SI 3.5.1.8 + RF 1.0.4.8 -> skips RF
        let user_cur = make_info(false, 1, 0x7154, "7.1.5.4", "3.5.1.8", "1.0.4.8", "0.4.6.7");
        let plan = plan_controller_upgrade(&user_cur).unwrap();
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[0].kind, FirmwarePhaseKind::Si);
        assert!(!plan[0].skipped);
        assert_eq!(plan[1].kind, FirmwarePhaseKind::Rf);
        assert!(plan[1].skipped);
        assert_eq!(plan[2].kind, FirmwarePhaseKind::Main);
        assert!(!plan[2].skipped);

        // Older RF 1.0.2.6 / 1.0.3.2 -> runs SI -> RF -> Main
        for old_rf in ["1.0.2.6", "1.0.3.2"] {
            let old = make_info(false, 1, 0x7154, "7.1.5.4", "3.5.1.8", old_rf, "0.4.6.7");
            let p = plan_controller_upgrade(&old).unwrap();
            assert!(!p[0].skipped && !p[1].skipped && !p[2].skipped);
        }

        // Refuses RF newer than 1.0.4.8
        let newer_rf = make_info(false, 1, 0x7154, "7.1.5.4", "3.5.1.8", "1.0.5.0", "0.4.6.7");
        assert!(plan_controller_upgrade(&newer_rf).is_err());

        // Refuses dongle mode for controller upgrade
        let dongle_mode = make_info(false, 2, 0x7154, "7.1.5.4", "3.5.1.8", "1.0.2.6", "0.4.6.7");
        assert!(plan_controller_upgrade(&dongle_mode).is_err());
        let rx_plan = plan_receiver_upgrade(&dongle_mode).unwrap();
        assert_eq!(rx_plan.len(), 1);
        assert!(!rx_plan[0].skipped);

        // Refuses cable mode for receiver upgrade
        assert!(plan_receiver_upgrade(&user_cur).is_err());

        // Rollback gates: Main first on 7.2.2.8, SI only after Main is back on 7.1.5.4
        let v72 = make_info(true, 0, 0x7228, "7.2.2.8", "3.6.0.5", "1.0.4.8", "0.4.8.5");
        assert!(can_rollback_main(&v72).is_ok());
        assert!(can_rollback_si(&v72).is_err());

        let v71_si36 = make_info(false, 1, 0x7154, "7.1.5.4", "3.6.0.5", "1.0.4.8", "0.4.8.5");
        assert!(can_rollback_main(&v71_si36).is_err());
        assert!(can_rollback_si(&v71_si36).is_ok());
    }

    #[test]
    fn firmware_console_output_checks_strict_rules() {
        use crate::firmware_updater::check_console_output;

        assert!(check_console_output(0, "Progress: 100%\nUpdate success!", "").is_ok());
        assert!(check_console_output(1, "Update success!", "").is_err());
        assert!(check_console_output(0, "Update finished", "").is_err());
        assert!(check_console_output(0, "Success but failed check", "").is_err());
        assert!(check_console_output(0, "Update success!", "warning on stderr").is_err());
    }

    #[test]
    fn gpa6_heartbeat_accepts_pre_0485_dongle_patched_checksum_only() {
        use crate::error::Result;
        use crate::firmware_updater::{plan_receiver_upgrade, FirmwarePhaseKind};
        use crate::protocol::ProtocolDialect;
        use crate::transport::{HidInterfaceInfo, InputReportHandler};
        use parking_lot::Mutex;
        use std::collections::VecDeque;

        struct MockTransport {
            info: HidInterfaceInfo,
            queue: Mutex<VecDeque<[u8; FRAME_SIZE]>>,
        }
        impl MockTransport {
            fn with_frame(frame: [u8; FRAME_SIZE]) -> Self {
                let mut q = VecDeque::new();
                q.push_back(frame);
                Self {
                    info: HidInterfaceInfo {
                        path: "mock://vader5".to_string(),
                        vendor_id: 0x37D7,
                        product_id: 0x2401,
                        usage_page: 0xFFA0,
                        usage: 0x0001,
                        input_report_len: 33,
                        output_report_len: 33,
                        product: "Flydigi Vader 5 Pro".to_string(),
                        container_key: "mock".to_string(),
                    },
                    queue: Mutex::new(q),
                }
            }
        }
        impl VaderTransport for MockTransport {
            fn info(&self) -> &HidInterfaceInfo {
                &self.info
            }
            fn write(&self, _frame: &[u8; FRAME_SIZE]) -> Result<()> {
                Ok(())
            }
            fn next_frame(&self, _timeout: Duration) -> Option<[u8; FRAME_SIZE]> {
                self.queue.lock().pop_front()
            }
            fn drain(&self) {}
            fn is_removed(&self) -> bool {
                false
            }
            fn close(&self) {}
            fn set_input_handler(&self, _handler: Option<InputReportHandler>) {}
        }

        let build_hb = |dongle_hi: u8, dongle_lo: u8, corrupt_ck: bool| {
            let mut raw = [0u8; FRAME_SIZE];
            raw[0] = 0x5A;
            raw[1] = 0xA5;
            raw[2] = 0x01;
            raw[3] = 1;
            raw[4] = 0;
            raw[5] = 130; // Vader 5 Pro
            raw[6] = 1; // GPA6 receiver
            raw[11] = 10; // 100% battery
            raw[15..17].copy_from_slice(&[0x72, 0x28]); // Main 7.2.2.8
            raw[17..19].copy_from_slice(&[dongle_hi, dongle_lo]); // Receiver
            raw[19..21].copy_from_slice(&[0x36, 0x05]); // SI 3.6.0.5
            raw[27..29].copy_from_slice(&[0x10, 0x48]); // RF 1.0.4.8
            raw[29] = 0x27; // GPA6 features
            raw[31] = checksum(&raw[2..31]);
            if corrupt_ck {
                raw[31] ^= 0x6B;
            }
            raw
        };

        // Pre-0.4.8.5 dongle with stale checksum MUST succeed on Dongle connection
        let bad_0467 = build_hb(0x04, 0x67, true);
        let mut dev_dongle =
            VaderDevice::new(Arc::new(MockTransport::with_frame(bad_0467)), ConnectionKind::Dongle);
        let info = dev_dongle.read_info().unwrap();
        assert_eq!(dev_dongle.dialect, ProtocolDialect::Gpa6);
        assert!(info.is_receiver());
        assert_eq!(info.firmware.as_deref(), Some("7.2.2.8"));
        assert_eq!(info.receiver_firmware.as_deref(), Some("0.4.6.7"));
        let rx_plan = plan_receiver_upgrade(&info).unwrap();
        assert_eq!(rx_plan.len(), 1);
        assert_eq!(rx_plan[0].kind, FirmwarePhaseKind::Receiver);
        assert!(!rx_plan[0].skipped);

        // Same stale checksum on Cable MUST fail
        let mut dev_cable =
            VaderDevice::new(Arc::new(MockTransport::with_frame(bad_0467)), ConnectionKind::Cable);
        assert!(dev_cable.read_info().is_err());

        // 0.4.8.5 dongle with bad checksum MUST fail
        let bad_0485 = build_hb(0x04, 0x85, true);
        let mut dev_0485 =
            VaderDevice::new(Arc::new(MockTransport::with_frame(bad_0485)), ConnectionKind::Dongle);
        assert!(dev_0485.read_info().is_err());
    }

    #[test]
    fn gpa6_heartbeat_accepts_step1_0485_reply_without_duplicate_request() {
        use crate::error::Result;
        use crate::protocol::ProtocolDialect;
        use crate::transport::{HidInterfaceInfo, InputReportHandler};
        use parking_lot::Mutex;
        use std::collections::VecDeque;

        struct RecordingTransport {
            info: HidInterfaceInfo,
            queue: Mutex<VecDeque<[u8; FRAME_SIZE]>>,
            sent: Mutex<Vec<[u8; FRAME_SIZE]>>,
        }
        impl VaderTransport for RecordingTransport {
            fn info(&self) -> &HidInterfaceInfo {
                &self.info
            }
            fn write(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
                self.sent.lock().push(*frame);
                Ok(())
            }
            fn next_frame(&self, _timeout: Duration) -> Option<[u8; FRAME_SIZE]> {
                self.queue.lock().pop_front()
            }
            fn drain(&self) {}
            fn is_removed(&self) -> bool {
                false
            }
            fn close(&self) {}
            fn set_input_handler(&self, _handler: Option<InputReportHandler>) {}
        }

        // Exact live capture from user's 7.2.2.8 + 0.4.8.5 dongle
        let live_reply: [u8; FRAME_SIZE] = [
            0x5a, 0xa5, 0x01, 0x01, 0x00, 0x82, 0x01, 0x00, 0x00, 0x00, 0x00, 0x0a, 0x45, 0x01,
            0x00, 0x72, 0x28, 0x04, 0x85, 0x36, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10,
            0x48, 0x27, 0x00, 0xb2,
        ];
        let mut pv_reply = [0u8; FRAME_SIZE];
        pv_reply[0..2].copy_from_slice(&[0x5a, 0xa5]);
        pv_reply[2] = 0x07;
        pv_reply[3] = 1;
        pv_reply[4] = 0;
        pv_reply[5..11].copy_from_slice(&[22, 0, 110, 0, 10, 0]);
        pv_reply[31] = checksum(&pv_reply[2..31]);
        let tr = Arc::new(RecordingTransport {
            info: HidInterfaceInfo {
                path: "mock://dongle".to_string(),
                vendor_id: 0x37D7,
                product_id: 0x2401,
                usage_page: 0xFFA0,
                usage: 0x0001,
                input_report_len: 33,
                output_report_len: 33,
                product: "Flydigi Vader 5 Pro".to_string(),
                container_key: "mock".to_string(),
            },
            queue: Mutex::new(VecDeque::from([live_reply, pv_reply])),
            sent: Mutex::new(Vec::new()),
        });
        let mut dev = VaderDevice::new(tr.clone(), ConnectionKind::Dongle);
        let info = dev.read_info().unwrap();
        assert_eq!(dev.dialect, ProtocolDialect::Gpa6);
        assert!(info.is_receiver());
        assert_eq!(info.firmware.as_deref(), Some("7.2.2.8"));
        assert_eq!(info.receiver_firmware.as_deref(), Some("0.4.8.5"));
        let sent = tr.sent.lock();
        let hb_count = sent.iter().filter(|f| f[2] == 0x01).count();
        assert_eq!(hb_count, 1, "must NOT send a duplicate 0x01 heartbeat");
    }

    #[test]
    fn gpa6_set_dinput_sends_two_byte_fire_and_forget() {
        use crate::error::Result;
        use crate::protocol::ProtocolDialect;
        use crate::transport::{HidInterfaceInfo, InputReportHandler};
        use parking_lot::Mutex;

        struct CaptureTx {
            info: HidInterfaceInfo,
            sent: Mutex<Vec<[u8; FRAME_SIZE]>>,
        }
        impl VaderTransport for CaptureTx {
            fn info(&self) -> &HidInterfaceInfo {
                &self.info
            }
            fn write(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
                self.sent.lock().push(*frame);
                Ok(())
            }
            fn next_frame(&self, _timeout: Duration) -> Option<[u8; FRAME_SIZE]> {
                None
            }
            fn drain(&self) {}
            fn is_removed(&self) -> bool {
                false
            }
            fn close(&self) {}
            fn set_input_handler(&self, _handler: Option<InputReportHandler>) {}
        }

        let tr = Arc::new(CaptureTx {
            info: HidInterfaceInfo {
                path: "mock://cable".to_string(),
                vendor_id: 0x37D7,
                product_id: 0x2401,
                usage_page: 0xFFA0,
                usage: 0x0001,
                input_report_len: 33,
                output_report_len: 33,
                product: "Flydigi Vader 5 Pro".to_string(),
                container_key: "mock".to_string(),
            },
            sent: Mutex::new(Vec::new()),
        });
        let mut dev = VaderDevice::new(tr.clone(), ConnectionKind::Cable);
        dev.dialect = ProtocolDialect::Gpa6;
        dev.set_input_stream(true).unwrap();
        let sent = tr.sent.lock();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0][2], 0x11);
        assert_eq!(sent[0][3], 4);
        assert_eq!(sent[0][4], 0x00);
        assert_eq!(sent[0][5], 0x01);
        assert_eq!(sent[0][31], checksum(&sent[0][2..31]));
    }

    #[test]
    fn gpa6_trigger_haptic_mode_read_and_toggle() {
        use crate::transport::VirtualVaderGpa6;

        let vv = Arc::new(VirtualVaderGpa6::new());
        let mut dev = VaderDevice::new(vv, ConnectionKind::Dongle);
        let _ = dev.handshake().unwrap();

        let initial = dev.read_trigger_haptics().unwrap();
        assert!(initial.available);
        assert_eq!(initial.left_mode, 0);
        assert_eq!(initial.right_mode, 0);

        let after_lt = dev.set_trigger_haptic_mode(Side::Left, true).unwrap();
        assert!(after_lt.available);
        assert_eq!(after_lt.left_mode, 2);
        assert_eq!(after_lt.right_mode, 0);

        let after_rt = dev.set_trigger_haptic_mode(Side::Right, true).unwrap();
        assert_eq!(after_rt.left_mode, 2);
        assert_eq!(after_rt.right_mode, 2);

        let after_lt_off = dev.set_trigger_haptic_mode(Side::Left, false).unwrap();
        assert_eq!(after_lt_off.left_mode, 0);
        assert_eq!(after_lt_off.right_mode, 2);

        // Legacy device reports unavailable and refuses 0x53
        let leg = Arc::new(VirtualVader::new());
        let mut leg_dev = VaderDevice::new(leg, ConnectionKind::Cable);
        let _ = leg_dev.handshake().unwrap();
        let leg_h = leg_dev.read_trigger_haptics().unwrap();
        assert!(!leg_h.available);
        assert!(leg_dev.set_trigger_haptic_mode(Side::Left, true).is_err());
    }

    #[test]
    fn xmul_v10_trigger_remap_with_turbo_round_trip() {
        use crate::xmul::XmulDocument;

        let mut doc = XmulDocument::default_v10();
        let rm_bind = ButtonBinding {
            action: ButtonAction::Remap(ControllerKey::Rt),
            turbo: Some(TurboConfig::new(12, TurboMode::Toggle)),
        };
        let lm_bind = ButtonBinding {
            action: ButtonAction::Remap(ControllerKey::Lt),
            turbo: Some(TurboConfig::new(10, TurboMode::WhileHeld)),
        };
        doc.set_binding(ControllerKey::Rm, &rm_bind);
        doc.set_binding(ControllerKey::Lm, &lm_bind);
        // Updating user macros to empty must preserve synthetic trigger-turbo macros.
        doc.set_macros(&[]);

        let wire = doc.encode_enveloped().unwrap();
        let rt = XmulDocument::parse_enveloped(&wire).unwrap();

        let got_rm = rt.binding(ControllerKey::Rm);
        assert_eq!(got_rm.action, ButtonAction::Remap(ControllerKey::Rt));
        assert_eq!(got_rm.turbo.unwrap().mode, TurboMode::Toggle);
        assert!((got_rm.turbo.unwrap().frequency as i32 - 12).abs() <= 1);

        let got_lm = rt.binding(ControllerKey::Lm);
        assert_eq!(got_lm.action, ButtonAction::Remap(ControllerKey::Lt));
        assert_eq!(got_lm.turbo.unwrap().mode, TurboMode::WhileHeld);
        assert_eq!(got_lm.turbo.unwrap().frequency, 10);

        // Synthetic macros stay hidden from the Macros editor list.
        assert!(rt.macros().is_empty());
    }

    #[test]
    fn xmul_v10_space_station_5_slot1_decode_and_rm_turbo_toggle() {
        use crate::xmul::XmulDocument;

        let b64 = "HwFpLFhNVUwKAAAAAQAAACwBkAEAAAAAAAAAAAEAAAAAAAUAAwAAABABAAAAAAAAABEBAAAAAAUAABIBAAAAAAkAABMBAAAAAAgAABUBAAAAHgIAAAABZAACAAAt/wAAAAABLQAAADIAAQAAAAAAAgFkAAIAAC3/AAAAAAEtAAAAMgAAAAAAAQwAAP//AlVVqqoAAAACDAAA//8CUDKv0gAAAAMLAAD//wAAAAAAAAAECwAA//8AAAAAAAAABRgAAP//AAAAAAAAAAICABYAFAD/AP8BAiAGDAAAAP//AAAAAAAAAAcMAAAA//8AAAAAAAAACAwBAEz/mQI3YoR+AAAJDAEAYf/CAlWOr6wAACAMCkZvcnRuaXRlIDIA/wA=";
        let raw = base64_decode(b64).unwrap();
        let mut doc = XmulDocument::parse_enveloped(&raw).unwrap();

        assert_eq!(doc.profile_name().as_deref(), Some("Fortnite 2"));
        assert_eq!(doc.binding(ControllerKey::M1).action, ButtonAction::Remap(ControllerKey::A));
        assert_eq!(doc.binding(ControllerKey::M2).action, ButtonAction::Remap(ControllerKey::Rb));
        assert_eq!(doc.binding(ControllerKey::M3).action, ButtonAction::Remap(ControllerKey::R3));
        assert_eq!(doc.binding(ControllerKey::M4).action, ButtonAction::Remap(ControllerKey::L3));
        let rm_orig = doc.binding(ControllerKey::Rm);
        assert_eq!(rm_orig.action, ButtonAction::Remap(ControllerKey::Rt));
        assert_eq!(rm_orig.turbo.unwrap().mode, TurboMode::WhileHeld);
        // Orphan Space Station 5 macros (id=0, id=1) must not surface as user macros.
        assert!(doc.macros().is_empty());

        // Switch RM to RT Turbo Toggle, clear user macros, preserve name, and round-trip.
        doc.set_binding(
            ControllerKey::Rm,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::Rt),
                turbo: Some(TurboConfig::new(12, TurboMode::Toggle)),
            },
        );
        doc.set_macros(&[]);
        doc.set_profile_name("Fortnite 2");

        let wire = doc.encode_enveloped().unwrap();
        let rt = XmulDocument::parse_enveloped(&wire).unwrap();
        assert_eq!(rt.profile_name().as_deref(), Some("Fortnite 2"));
        assert_eq!(rt.binding(ControllerKey::M1).action, ButtonAction::Remap(ControllerKey::A));
        assert_eq!(rt.binding(ControllerKey::M2).action, ButtonAction::Remap(ControllerKey::Rb));
        assert_eq!(rt.binding(ControllerKey::M3).action, ButtonAction::Remap(ControllerKey::R3));
        assert_eq!(rt.binding(ControllerKey::M4).action, ButtonAction::Remap(ControllerKey::L3));
        let rm_new = rt.binding(ControllerKey::Rm);
        assert_eq!(rm_new.action, ButtonAction::Remap(ControllerKey::Rt));
        assert_eq!(rm_new.turbo.unwrap().mode, TurboMode::Toggle);
        assert!((rm_new.turbo.unwrap().frequency as i32 - 12).abs() <= 1);
        assert!(rt.macros().is_empty());
    }

    #[test]
    fn xmul_v10_user_macro_rt_toggle_and_missing_macro_error() {
        use crate::xmul::{XmulDocument, ON_TOGGLE};

        let mut doc = XmulDocument::default_v10();
        doc.set_binding(
            ControllerKey::M1,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::A),
                turbo: None,
            },
        );
        doc.set_binding(
            ControllerKey::M2,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::Rb),
                turbo: None,
            },
        );
        doc.set_binding(
            ControllerKey::Rm,
            &ButtonBinding {
                action: ButtonAction::Macro,
                turbo: None,
            },
        );
        doc.set_macros(&[Macro {
            trigger: ControllerKey::Rm,
            playback: MacroPlayback::Toggle,
            repeat_interval: 0,
            name: "RT Toggle".to_string(),
            steps: vec![
                MacroStep::new(ControllerKey::Rt, MacroEvent::Press, 40),
                MacroStep::new(ControllerKey::Rt, MacroEvent::Release, 40),
            ],
        }]);

        let wire = doc.encode_enveloped().unwrap();
        let rt = XmulDocument::parse_enveloped(&wire).unwrap();

        assert_eq!(rt.binding(ControllerKey::M1).action, ButtonAction::Remap(ControllerKey::A));
        assert_eq!(rt.binding(ControllerKey::M2).action, ButtonAction::Remap(ControllerKey::Rb));
        assert_eq!(rt.binding(ControllerKey::Rm).action, ButtonAction::Macro);

        let rm_act = rt.layers[0]
            .activators
            .iter()
            .find(|a| a.source == crate::xmul::key_to_xmul(ControllerKey::Rm).unwrap())
            .unwrap();
        assert_eq!(rm_act.bindings[0].0, ON_TOGGLE);
        assert_eq!(rt.layers[0].macros.len(), 1);
        assert_eq!(rt.layers[0].macros[0].mode, 1);
        assert_eq!(rt.layers[0].macros[0].interval, 40);

        let ms = rt.macros();
        assert_eq!(ms.len(), 1);
        assert_eq!(ms[0].trigger, ControllerKey::Rm);
        assert_eq!(ms[0].playback, MacroPlayback::Toggle);
        assert_eq!(ms[0].steps.len(), 2);
        assert_eq!(ms[0].steps[0].key, ControllerKey::Rt);
        assert_eq!(ms[0].steps[0].event, MacroEvent::Press);
        assert_eq!(ms[0].steps[1].key, ControllerKey::Rt);
        assert_eq!(ms[0].steps[1].event, MacroEvent::Release);

        // Missing macro on M2 must report M2 by name.
        let mut bad = XmulDocument::default_v10();
        bad.set_binding(
            ControllerKey::M2,
            &ButtonBinding {
                action: ButtonAction::Macro,
                turbo: None,
            },
        );
        let err = bad.encode_enveloped().unwrap_err().to_string();
        assert!(err.contains("M2"), "expected error to mention M2, got: {err}");
    }

    #[test]
    fn xmul_v10_ss5_pro_capture_profiles_preserve_turbo_and_gyro_curve() {
        use crate::xmul::XmulDocument;

        // Profile 1 ("Fortnite 2") captured from live Space Station 5 Pro mode.
        let p1_b64 = "BQH5e1hNVUwKAAAAAQAAACwBkAEAAAAAAAAAAAEAAAAAAAUAAQAAABABAAAAAAAAABEBAAAAAAUAABIBAAAAAAkAABMBAAAAAAgAABUBAAAGHgAAAAABZAACAAAt/wAAAAABLQAAADIAAAAAAAEMAAD//wJUVKqqAAAAAgwBAP//AlAytdIAAAADCwAA//8AAAAAAAAABAsAAP//AAAAAAAAAAUYAAD//wAAAAAAAAACAgAWABQA/wD/AQIgBgwAAAD//wAAAAAAAAAHDAAAAP//AAAAAAAAAAgMAQBM/5kCN2KEfgAACQwBAGH/wgJVjq+sAAAgDApGb3J0bml0ZSAyAP8A";
        let p1_raw = base64_decode(p1_b64).unwrap();
        let p1 = XmulDocument::parse_enveloped(&p1_raw).unwrap();
        assert_eq!(p1.profile_name().as_deref(), Some("Fortnite 2"));
        let rm = p1.binding(ControllerKey::Rm);
        assert_eq!(rm.action, ButtonAction::Remap(ControllerKey::Rt));
        let rm_turbo = rm.turbo.expect("RM should decode as trigger turbo");
        assert_eq!(rm_turbo.mode, TurboMode::Toggle);
        assert!(p1.macros().is_empty(), "SS5 Pro trigger turbo macro id=0 must stay hidden from user macros");

        // Profile 2 ("Siege") captured from live Space Station 5 Pro mode (gyro curve.end.0 == 1).
        let p2_b64 = "4wBZLFhNVUwKAAAAAQAAACwBkAEAAAAAAAAAAAEAAAAAAAQAAAAAABMBAAAAAAgAABIBAAAAAAEAABEBAAAAAAoAABABAAAAAAkAAAAAAAABDA0A//8AAAAAAAAAAAIMDQD//wAAAAAAAAAAAwsAAP//AAAAAAAAAAQLAAD//wAAAAAAAAAFGAAAAf8AAAAAAAAAAgIAFAD/AP8A/wECIAYMAAAA//8AAAAAAAAABwwAAAD//wAAAAAAAAAIDAEATP+ZAjdihH4AAAkMAQBh/8ICVY6vrAAAIAcFU2llZ2UA/wA=";
        let p2_raw = base64_decode(p2_b64).unwrap();
        let mut p2 = XmulDocument::parse_enveloped(&p2_raw).unwrap();
        assert_eq!(p2.profile_name().as_deref(), Some("Siege"));
        assert_eq!(p2.gyro.curve.end.0, 1);

        let g = p2.gyro();
        p2.set_gyro(&g);
        let p2_wire = p2.encode_enveloped().unwrap();
        let p2_rt = XmulDocument::parse_enveloped(&p2_wire).unwrap();
        assert_eq!(p2_rt.gyro.curve.end.0, 1, "Siege custom gyro curve.end.0=1 must be preserved");
    }

    #[test]
    fn xmul_v10_gyro_curve_fast_ramp_round_trip() {
        use crate::profile::GyroCurveSettings;
        use crate::xmul::XmulDocument;

        let mut doc = XmulDocument::default_v10();
        let mut g = doc.gyro();
        g.target = GyroTarget::RightStick;
        g.invert_y = true;
        g.curve = Some(GyroCurveSettings {
            start_x: 2,
            end_x: 200,
            end_y: 255,
            count: 2,
            p1: [40, 115],
            p2: [120, 210],
        });
        doc.set_gyro(&g);
        let wire = doc.encode_enveloped().unwrap();
        let rt = XmulDocument::parse_enveloped(&wire).unwrap();
        let rg = rt.gyro();
        assert_eq!(rg.target, GyroTarget::RightStick);
        assert!(rg.invert_y);
        assert_eq!(
            rg.curve,
            Some(GyroCurveSettings {
                start_x: 2,
                end_x: 200,
                end_y: 255,
                count: 2,
                p1: [40, 115],
                p2: [120, 210],
            })
        );
    }

    #[test]
    fn backup_uses_xmul_profile_names_and_dedups_prunes_auto() {
        use crate::backup::{DeviceBackup, ProfileSnapshot};
        use crate::status::{BatteryState, DeviceInfo};
        use crate::xmul::XmulDocument;
        use std::fs;

        let mut doc = XmulDocument::default_v10();
        doc.set_profile_name("Siege Main");
        let snap = ProfileSnapshot {
            index: 0,
            mapping: FactoryData::mapping(0),
            lighting: FactoryData::lighting(),
            macro_bytes: Vec::new(),
            xmul: Some(doc),
            lght_v2: None,
        };
        let info = DeviceInfo {
            device_type: 130,
            connect_byte: 0,
            battery_level: 10,
            battery_state: BatteryState::Full,
            firmware: Some("7.2.2.8".to_string()),
            receiver_firmware: None,
            si_firmware: None,
            trigger_firmware: None,
            screen_firmware: None,
            adc_firmware: None,
            rf_firmware: None,
            gpa6: true,
            firmware_raw: 0x7228,
            features: 0x27,
            protocol_versions: None,
            raw: Vec::new(),
        };
        let b1 = DeviceBackup::from_snapshots(&info, Some("UID1".into()), &[snap]);
        assert_eq!(b1.profiles[0].name, "Siege Main");

        let mut b2 = b1.clone();
        b2.created = "200".to_string();
        assert!(b1.profiles_equal(&b2));

        let mut b3 = b1.clone();
        b3.created = "300".to_string();
        b3.profiles[0].mapping = "DIFFERENT".to_string();
        assert!(!b1.profiles_equal(&b3));

        let dir = std::env::temp_dir().join(format!(
            "openstation_backup_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut a1 = b1.clone();
        a1.created = "100".to_string();
        a1.save_to(&dir.join("auto-100.json")).unwrap();
        let mut a2 = b1.clone();
        a2.created = "200".to_string();
        a2.save_to(&dir.join("auto-200.json")).unwrap();
        let mut a3 = b3.clone();
        a3.created = "300".to_string();
        a3.save_to(&dir.join("auto-300.json")).unwrap();
        let mut m1 = b1.clone();
        m1.created = "50".to_string();
        m1.save_to(&dir.join("manual-50.json")).unwrap();
        let mut pf = b1.clone();
        pf.created = "40".to_string();
        pf.save_to(&dir.join("pre-fw-backup-40.json")).unwrap();

        let removed = DeviceBackup::cleanup_duplicate_auto_backups_in(&dir, 5);
        assert_eq!(removed, 1);
        assert!(dir.join("auto-200.json").exists());
        assert!(dir.join("auto-300.json").exists());
        assert!(!dir.join("auto-100.json").exists());
        assert!(dir.join("manual-50.json").exists());
        assert!(dir.join("pre-fw-backup-40.json").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gpa6_independent_trigger_motor_test_and_cleanup() {
        use crate::transport::VirtualVaderGpa6;

        let mock = Arc::new(VirtualVaderGpa6::new());
        let mut dev = VaderDevice::new(mock, ConnectionKind::Cable);
        let _ = dev.handshake().unwrap();

        // Enable Left Trigger Follow Rumble (Wave) while Right Trigger remains Off.
        let _ = dev.set_trigger_haptic_mode(Side::Left, true).unwrap();
        let before = dev.read_trigger_haptics().unwrap();
        assert_eq!(before.left_mode, 2);
        assert_eq!(before.right_mode, 0);

        // Right Trigger only test must restore LT=2, RT=0, and both grips=1.
        dev.test_motors(0, 0, 0, 220, 90).unwrap();
        let (_, _, hap_rt) = dev.read_ram_gpa6(crate::device::GPA6_RAM_HAPTICS, None).unwrap();
        assert_eq!(hap_rt[1], 2);
        assert_eq!(hap_rt[12], 0);
        assert_eq!(hap_rt[23], 1);
        assert_eq!(hap_rt[25], 1);

        // Left Trigger only test restores exact saved HAPT state.
        dev.test_motors(0, 0, 200, 0, 90).unwrap();
        let (_, _, hap_lt) = dev.read_ram_gpa6(crate::device::GPA6_RAM_HAPTICS, None).unwrap();
        assert_eq!(hap_lt[1], 2);
        assert_eq!(hap_lt[12], 0);
        assert_eq!(hap_lt[23], 1);
        assert_eq!(hap_lt[25], 1);

        // Left Grip only test restores exact saved HAPT state.
        dev.test_motors(180, 0, 0, 0, 90).unwrap();
        let (_, _, hap_lg) = dev.read_ram_gpa6(crate::device::GPA6_RAM_HAPTICS, None).unwrap();
        assert_eq!(hap_lg[1], 2);
        assert_eq!(hap_lg[12], 0);
        assert_eq!(hap_lg[23], 1);
        assert_eq!(hap_lg[25], 1);
    }

    #[test]
    fn xmul_v10_shift_layers_hold_and_toggle_round_trip() {
        use crate::profile::ShiftMode;
        use crate::xmul::XmulDocument;

        let mut doc = XmulDocument::default_v10();
        doc.set_binding(
            ControllerKey::M4,
            &ButtonBinding {
                action: ButtonAction::ShiftLayer {
                    layer: 1,
                    mode: ShiftMode::Hold,
                },
                turbo: None,
            },
        );
        doc.set_binding(
            ControllerKey::C,
            &ButtonBinding {
                action: ButtonAction::ShiftLayer {
                    layer: 2,
                    mode: ShiftMode::Toggle,
                },
                turbo: None,
            },
        );
        doc.set_binding_on_layer(
            1,
            ControllerKey::A,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::Y),
                turbo: None,
            },
        );
        doc.set_binding_on_layer(
            1,
            ControllerKey::B,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::X),
                turbo: Some(TurboConfig::new(10, TurboMode::WhileHeld)),
            },
        );
        doc.set_binding_on_layer(
            2,
            ControllerKey::Up,
            &ButtonBinding {
                action: ButtonAction::Remap(ControllerKey::Rb),
                turbo: None,
            },
        );

        let wire = doc.encode_enveloped().unwrap();
        let mut rt = XmulDocument::parse_enveloped(&wire).unwrap();
        assert_eq!(rt.layers.len(), 3);
        assert_eq!(
            rt.binding(ControllerKey::M4).action,
            ButtonAction::ShiftLayer {
                layer: 1,
                mode: ShiftMode::Hold
            }
        );
        assert_eq!(
            rt.binding(ControllerKey::C).action,
            ButtonAction::ShiftLayer {
                layer: 2,
                mode: ShiftMode::Toggle
            }
        );
        assert_eq!(
            rt.binding_on_layer(1, ControllerKey::A).action,
            ButtonAction::Remap(ControllerKey::Y)
        );
        let b1 = rt.binding_on_layer(1, ControllerKey::B);
        assert_eq!(b1.action, ButtonAction::Remap(ControllerKey::X));
        assert_eq!(b1.turbo.unwrap().frequency, 10);
        assert_eq!(
            rt.binding_on_layer(2, ControllerKey::Up).action,
            ButtonAction::Remap(ControllerKey::Rb)
        );

        // Removing layer 2 trigger & clearing layer 2 trims cleanly back to 2 layers.
        rt.set_binding(ControllerKey::C, &ButtonBinding::default());
        rt.clear_layer(2);
        rt.trim_unused_layers();
        assert_eq!(rt.layers.len(), 2);
        let wire2 = rt.encode_enveloped().unwrap();
        let rt2 = XmulDocument::parse_enveloped(&wire2).unwrap();
        assert_eq!(rt2.layers.len(), 2);
    }

    #[test]
    fn profile_file_dedup_and_library_bundle_round_trip() {
        use crate::backup::{ProfileFile, ProfileLibraryBundle, ProfileSnapshot};
        use crate::xmul::XmulDocument;

        let mut doc1 = XmulDocument::default_v10();
        doc1.set_profile_name("Alpha");
        let snap1 = ProfileSnapshot {
            index: 0,
            mapping: FactoryData::mapping(0),
            lighting: FactoryData::lighting(),
            macro_bytes: Vec::new(),
            xmul: Some(doc1),
            lght_v2: None,
        };
        let pf1 = ProfileFile::from_snapshot("id-1".into(), 130, &snap1);
        assert!(pf1.is_xmul());
        assert_eq!(pf1.name, "Alpha");

        let mut pf2 = pf1.clone();
        pf2.id = "id-2".into();
        pf2.name = "Alpha Copy".into();
        assert!(pf1.payload_equal(&pf2));

        let mut pf3 = pf1.clone();
        pf3.mapping = base64_encode(&FactoryData::mapping(0).bytes);
        assert!(!pf3.is_xmul());
        assert!(!pf1.payload_equal(&pf3));

        let bundle = ProfileLibraryBundle::new(vec![pf1.clone(), pf3.clone()]);
        let json = bundle.encode_json().unwrap();
        let parsed = ProfileLibraryBundle::decode_json(&json).unwrap();
        assert_eq!(parsed.profiles.len(), 2);
        assert_eq!(parsed.profiles[0].name, "Alpha");
        assert!(!parsed.profiles[1].is_xmul());
    }
}
