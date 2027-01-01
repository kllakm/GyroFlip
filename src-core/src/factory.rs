use crate::lighting::LightingConfig;
use crate::profile::MappingProfile;

/// Factory-default Vader 5 Pro state (firmware 7.1.5.0), ported from OpenVader `FactoryData.swift`.
pub struct FactoryData;

impl FactoryData {
    pub fn mapping(profile: usize) -> MappingProfile {
        let mut b = vec![0xFFu8; MappingProfile::SIZE];
        let put = |buf: &mut [u8], offset: usize, bytes: &[u8]| {
            buf[offset..offset + bytes.len()].copy_from_slice(bytes);
        };
        put(
            &mut b,
            0,
            &[
                0x02, 0x03, 0x4D, 0x20, 0x04, 0x28, 0xA0, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00,
            ],
        );
        for i in 0..32 {
            put(&mut b, 13 + 3 * i, &[0xFF, 0x00, 0x00]);
        }
        let stick = [0x00, 0x05, 0x3F, 0x3F, 0x7F, 0x7F, 0x7F];
        put(&mut b, 109, &stick);
        put(&mut b, 116, &stick);
        let trigger = [0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF];
        put(&mut b, 123, &trigger);
        put(&mut b, 130, &trigger);
        put(
            &mut b,
            137,
            &[0x00, 0x0C, 0x00, 0x04, 0x19, 0x14, 0x00, 0x00],
        );
        put(
            &mut b,
            145,
            &[0x00, 0x00, 0x3C, 0xFF, 0x32, 0x00, 0x50, 0xFF, 0x32],
        );
        let gears = [
            0x01, 0x33, 0x72, 0x05, 0x01, 0x32, 0x00, 0xFF, 0x28, 0x78, 0x05, 0x00, 0x32, 0x00,
        ];
        b[154] = 0x00;
        put(&mut b, 155, &gears);
        put(&mut b, 169, &gears);
        put(&mut b, 183, &[0x00, 0x00]);
        let mut force = [0u8; 20];
        force[..8].copy_from_slice(&[0x00, 0x00, 0x0A, 0x0A, 0x64, 0x01, 0xFF, 0x46]);
        put(&mut b, 185, &force);
        put(&mut b, 205, &force);
        put(&mut b, 230, &[0u8; 6]);
        // Name "配置N" ("configuration N"), UTF-16LE, zero-padded to 16 bytes
        let mut name = [0u8; 16];
        name[..6].copy_from_slice(&[0x4D, 0x91, 0x6E, 0x7F, 0x31 + (profile as u8), 0x00]);
        put(&mut b, 770, &name);
        let table = [
            0x00, 0x2D, 0x3A, 0x47, 0x54, 0x61, 0x6E, 0x7B, 0x89, 0x96, 0x00, 0x00,
        ];
        put(&mut b, 790, &table);
        put(&mut b, 802, &table);
        put(&mut b, 820, &[0x03, 0x03, 0x03, 0x03, 0x03]);
        put(&mut b, 830, &[0x00, 0x3F, 0x3F, 0x7F, 0x7F, 0x7F]);
        MappingProfile::new(b)
    }

    /// Factory 10 LED × 10 frame light-bar animation (320 bytes).
    pub fn lighting() -> LightingConfig {
        let hex = concat!(
            "000300000904140a0700ffffffffffffffffffff9f0060b60049d4002bff0000d42a00b649009f60008e7100808000718e",
            "0071008e8000808e00719f0060b60049d4002bff0000d42a00b649009f60002a00d54900b660009f71008e8000808e0071",
            "9f0060b60049d4002bff00000049b6002bd40000ff2a00d54900b660009f71008e8000808e00719f006000808000718e00",
            "609f0049b6002bd40000ff2a00d54900b660009f71008e00b649009f60008e7100808000718e00609f0049b6002bd40000",
            "ff2a00d52bd40000ff0000d52a00b649009f60008e7100808000718e00609f0049b6718e00609f0049b6002bd40000ff00",
            "00d52a00b649009f60008e710080809f60008e7100808000718e00609f0049b6002bd40000ff0000d52a00b649ff0000d4",
            "2a00b649009f60008e7100808000718e00609f0049b6002bd400"
        );
        LightingConfig::new(decode_hex(hex))
    }

    pub fn macro_bytes() -> Vec<u8> {
        let mut b = vec![0xFFu8; 1660];
        b[0] = 0x00;
        b[1] = 0x01;
        for byte in &mut b[2..24] {
            *byte = 0;
        }
        for byte in &mut b[1656..1660] {
            *byte = 0;
        }
        b
    }
}

fn decode_hex(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        let pair = std::str::from_utf8(&bytes[i..i + 2]).unwrap_or("00");
        out.push(u8::from_str_radix(pair, 16).unwrap_or(0));
        i += 2;
    }
    out
}
