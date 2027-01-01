use openstation_core::backup::DeviceBackup;
use openstation_core::device::VaderDevice;
use openstation_core::input::InputState;
use openstation_core::keys::ControllerKey;
use openstation_core::profile::{ButtonAction, ButtonBinding, GyroActivation, GyroTarget};
use openstation_core::protocol::{hex_string, Command};
use openstation_core::status::HardwareStatus;
use openstation_core::transport::WindowsHidDiscovery;
use std::collections::BTreeSet;
use std::env;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const USAGE: &str = "\
openstation-ctl — configure a Flydigi Vader 5 Pro from Windows

Reading
  list                                 List attached Flydigi HID interfaces
  info                                 Show identity, battery, firmware, and settings
  profiles                             List the four on-board profiles
  dump <1-4>                           Dump raw hex bytes of one profile
  monitor [seconds]                    Stream live input (sticks, buttons, gyro)

Writing (every write is read back and verified)
  backup [file.json]                   Save all 4 profiles to JSON
  restore <file.json> [1-4]            Restore a backup (or a single profile)
  activate <1-4>                       Switch the running profile
  rename <1-4> <name>                  Rename a profile (up to 10 chars)
  remap <1-4> <button> <target|default>
  gyro <1-4> <off|left|right> [key=LT] [hold|toggle] [sensitivity=0-100] [deadzone=0-100]
  rumble [ms]                          Pulse grip motors

Set OPENSTATION_TRACE=1 to log every HID frame.
";

fn parse_profile(s: &str) -> Result<usize, String> {
    let n: usize = s.parse().map_err(|_| "expected profile 1-4".to_string())?;
    if !(1..=4).contains(&n) {
        return Err("expected profile 1-4".to_string());
    }
    Ok(n - 1)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        print!("{USAGE}");
        return Ok(());
    };

    match cmd {
        "list" => {
            let all = WindowsHidDiscovery::flydigi_interfaces();
            if all.is_empty() {
                println!("No Flydigi HID interfaces found (VID 37D7).");
                return Ok(());
            }
            for i in &all {
                let tag = if i.usage_page == 0xFFA0 && (i.product_id >> 12) == 2 {
                    format!(
                        " [control: {}]",
                        WindowsHidDiscovery::connection_kind(i, &all).as_str()
                    )
                } else {
                    String::new()
                };
                println!(
                    "{:04x}:{:04x}  page=0x{:04X} usage=0x{:04X} in={} out={}  {}{}",
                    i.vendor_id,
                    i.product_id,
                    i.usage_page,
                    i.usage,
                    i.input_report_len,
                    i.output_report_len,
                    i.product,
                    tag
                );
            }
        }
        "info" => {
            let mut dev = VaderDevice::open_first()?;
            let info = dev.read_info()?;
            println!("Model          {} (type {})", info.model_name(), info.device_type);
            println!("Dialect        {}", dev.dialect.label());
            println!(
                "Connection     {}  USB {:04x}:{:04x} (in={} out={})",
                dev.connection_kind.as_str(),
                dev.transport.info().vendor_id,
                dev.transport.info().product_id,
                dev.transport.info().input_report_len,
                dev.transport.info().output_report_len
            );
            println!("Battery        {}", info.battery_description());
            for (label, val) in [
                ("Firmware", &info.firmware),
                ("Receiver", &info.receiver_firmware),
                ("SI chip", &info.si_firmware),
                ("Trigger", &info.trigger_firmware),
                ("Screen", &info.screen_firmware),
                ("ADC", &info.adc_firmware),
                ("RF chip", &info.rf_firmware),
            ] {
                if let Some(v) = val {
                    println!("{label:<15}{v}");
                }
            }
            if let Ok(uid) = dev.read_uid() {
                println!("{:<15}{uid}", "UID");
            }
            if let Ok(Some(name)) = dev.read_nickname() {
                println!("{:<15}{name}", "Name");
            }
            if let Ok(hw) = dev.hardware_status() {
                let sleep = HardwareStatus::SLEEP_CHOICES
                    .iter()
                    .find(|&&(m, _)| m == hw.sleep_minutes)
                    .map(|&(_, l)| l.to_string())
                    .unwrap_or_else(|| format!("{} minutes", hw.sleep_minutes));
                println!("{:<15}{sleep}", "Sleep after");
            }
            if let Ok(dr) = dev.data_report_status() {
                println!(
                    "{:<15}ctrl={} raw={} kb={} mouse={} 3rd={} holder={:?}",
                    "Data reports",
                    dr.controller_data,
                    dr.raw_input_stream,
                    dr.keyboard_data,
                    dr.mouse_data,
                    dr.third_party_control,
                    dr.controlled_by
                );
            }
            dev.close();
        }
        "profiles" => {
            let dev = VaderDevice::open_first()?;
            let versions = dev.profile_versions()?;
            let snaps = dev.read_all_snapshots()?;
            for s in snaps {
                let active = if s.index == versions.active { "*" } else { " " };
                if let Some(ref doc) = s.xmul {
                    let g = doc.gyro();
                    println!(
                        "{active} Profile {}  {:<12}  layout=XMUL v{}  crc=0x{:04X}  gyro={:?} sens={}/{} dz={} inv=({},{})",
                        s.index + 1,
                        format!("Profile {}", s.index + 1),
                        doc.version,
                        versions.data_versions[s.index],
                        g.target,
                        g.sensitivity_x,
                        g.sensitivity_y,
                        g.dead_zone,
                        g.invert_x,
                        g.invert_y
                    );
                } else {
                    let g = s.mapping.gyro();
                    println!(
                        "{active} Profile {}  {:<12}  layout={}  tag=0x{:04X}  gyro={:?} sens={}/{} dz={}",
                        s.index + 1,
                        s.mapping.name(),
                        s.mapping.layout_description(),
                        versions.data_versions[s.index],
                        g.target,
                        g.sensitivity_x,
                        g.sensitivity_y,
                        g.dead_zone
                    );
                }
            }
            dev.close();
        }
        "dump" => {
            let p = parse_profile(args.get(1).ok_or("missing profile 1-4")?)?;
            let dev = VaderDevice::open_first()?;
            let before = dev.profile_versions()?.active;
            let map = dev.read_blob(Command::ReadMapping, p)?;
            let light = dev.read_blob(Command::ReadLighting, p)?;
            let mac = dev.read_blob(Command::ReadMacros, p)?;
            let _ = dev.activate(before);
            println!("mapping ({} bytes):\n{}", map.len(), hex_string(&map));
            println!("lighting ({} bytes):\n{}", light.len(), hex_string(&light));
            println!("macros ({} bytes):\n{}", mac.len(), hex_string(&mac));
            dev.close();
        }
        "backup" => {
            let mut dev = VaderDevice::open_first()?;
            let b = dev.backup()?;
            let path = if let Some(p) = args.get(1) {
                let pb = PathBuf::from(p);
                b.save_to(&pb)?;
                pb
            } else {
                b.save_default("backup")?
            };
            println!("Backup saved to {}", path.display());
            dev.close();
        }
        "restore" => {
            let path = PathBuf::from(args.get(1).ok_or("missing backup file path")?);
            let only = if let Some(p) = args.get(2) {
                let mut set = BTreeSet::new();
                set.insert(parse_profile(p)?);
                Some(set)
            } else {
                None
            };
            let backup = DeviceBackup::load_from(&path)?;
            let dev = VaderDevice::open_first()?;
            dev.restore(&backup, only.as_ref())?;
            println!("Restored from {}", path.display());
            dev.close();
        }
        "activate" => {
            let p = parse_profile(args.get(1).ok_or("missing profile 1-4")?)?;
            let dev = VaderDevice::open_first()?;
            dev.activate(p)?;
            println!("Profile {} is now active.", p + 1);
            dev.close();
        }
        "rename" => {
            let p = parse_profile(args.get(1).ok_or("missing profile 1-4")?)?;
            let name = args.get(2).ok_or("missing name")?;
            let dev = VaderDevice::open_first()?;
            let mut m = dev.read_profile(p)?;
            m.set_name(name);
            let after = dev.commit(p, Some(m), None, None, None, None)?;
            println!("Profile {} renamed to {:?}", p + 1, after.mapping.name());
            dev.close();
        }
        "remap" => {
            let p = parse_profile(args.get(1).ok_or("missing profile 1-4")?)?;
            let src = ControllerKey::parse_cli(args.get(2).ok_or("missing button")?)
                .ok_or("unknown source button")?;
            let dst_str = args.get(3).ok_or("missing target button or 'default'")?;
            let binding = if dst_str.eq_ignore_ascii_case("default") {
                ButtonBinding::default()
            } else {
                let dst = ControllerKey::parse_cli(dst_str).ok_or("unknown target button")?;
                ButtonBinding {
                    action: ButtonAction::Remap(dst),
                    turbo: None,
                }
            };
            let dev = VaderDevice::open_first()?;
            let mut m = dev.read_profile(p)?;
            m.set_binding(src, &binding);
            let after = dev.commit(p, Some(m), None, None, None, None)?;
            println!(
                "Profile {} {} -> {}",
                p + 1,
                src.name(),
                after.mapping.binding(src).describe(src)
            );
            dev.close();
        }
        "gyro" => {
            let p = parse_profile(args.get(1).ok_or("missing profile 1-4")?)?;
            let target = match args.get(2).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("off") => GyroTarget::Off,
                Some("left") => GyroTarget::LeftStick,
                Some("right") => GyroTarget::RightStick,
                Some("mouse") => GyroTarget::Mouse,
                _ => return Err("expected off, left, right, or mouse".into()),
            };
            let dev = VaderDevice::open_first()?;
            if dev.dialect == openstation_core::protocol::ProtocolDialect::Gpa6 {
                let snap = dev.read_snapshot(p)?;
                let mut doc = snap.xmul.unwrap();
                let mut g = doc.gyro();
                g.target = target;
                for opt in &args[3..] {
                    let lower = opt.to_ascii_lowercase();
                    if lower == "hold" {
                        g.activation = GyroActivation::Hold;
                    } else if lower == "toggle" {
                        g.activation = GyroActivation::Toggle;
                    } else if let Some((k, v)) = lower.split_once('=') {
                        match k {
                            "key" => g.enable_key = ControllerKey::parse_cli(v),
                            "sensitivity" | "sens" => {
                                let val: u8 = v.parse()?;
                                g.sensitivity_x = val;
                                g.sensitivity_y = val;
                            }
                            "sens_x" | "sensx" => g.sensitivity_x = v.parse()?,
                            "sens_y" | "sensy" => g.sensitivity_y = v.parse()?,
                            "deadzone" | "dz" => g.dead_zone = v.parse()?,
                            "invert_x" => g.invert_x = v == "true" || v == "1",
                            "invert_y" => g.invert_y = v == "true" || v == "1",
                            _ => return Err(format!("unknown option: {opt}").into()),
                        }
                    }
                }
                doc.set_gyro(&g);
                let after = dev.commit_gpa6(p, Some(&doc), None)?;
                let ag = after.xmul.unwrap().gyro();
                println!(
                    "Profile {} gyro (XMUL v10): {:?}, {:?}, key={:?}, sens={}/{}, dz={}, inv=({},{})",
                    p + 1,
                    ag.target,
                    ag.activation,
                    ag.enable_key,
                    ag.sensitivity_x,
                    ag.sensitivity_y,
                    ag.dead_zone,
                    ag.invert_x,
                    ag.invert_y
                );
                dev.close();
                return Ok(());
            }
            let mut m = dev.read_profile(p)?;
            let mut g = m.gyro();
            g.target = target;
            for opt in &args[3..] {
                let lower = opt.to_ascii_lowercase();
                if lower == "hold" {
                    g.activation = GyroActivation::Hold;
                } else if lower == "toggle" {
                    g.activation = GyroActivation::Toggle;
                } else if let Some((k, v)) = lower.split_once('=') {
                    match k {
                        "key" => g.enable_key = ControllerKey::parse_cli(v),
                        "sensitivity" | "sens" => {
                            let val: u8 = v.parse()?;
                            g.sensitivity_x = val;
                            g.sensitivity_y = val;
                        }
                        "sens_x" | "sensx" => g.sensitivity_x = v.parse()?,
                        "sens_y" | "sensy" => g.sensitivity_y = v.parse()?,
                        "deadzone" | "dz" => g.dead_zone = v.parse()?,
                        _ => return Err(format!("unknown option: {opt}").into()),
                    }
                }
            }
            m.set_gyro(&g);
            let after = dev.commit(p, Some(m), None, None, None, None)?;
            let ag = after.mapping.gyro();
            println!(
                "Profile {} gyro: {:?}, {:?}, key={:?}, sens={}/{}, dz={}",
                p + 1,
                ag.target,
                ag.activation,
                ag.enable_key,
                ag.sensitivity_x,
                ag.sensitivity_y,
                ag.dead_zone
            );
            dev.close();
        }
        "monitor" => {
            let secs: f64 = args
                .get(1)
                .map(|s| s.parse())
                .transpose()?
                .unwrap_or(10.0);
            let dev = VaderDevice::open_first()?;
            let latest = Arc::new(Mutex::new(None::<InputState>));
            let latest_cb = latest.clone();
            dev.set_input_handler(Some(Arc::new(move |frame| {
                if let Some(st) = InputState::from_report(&frame) {
                    *latest_cb.lock().unwrap() = Some(st);
                }
            })));
            dev.set_input_stream(true)?;
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                if let Some(st) = latest.lock().unwrap().clone() {
                    let btns: Vec<&str> = st.buttons.iter().map(|b| b.short()).collect();
                    print!(
                        "\rL({:+.2},{:+.2}) R({:+.2},{:+.2}) LT={:.2} RT={:.2} G({:+6.1},{:+6.1},{:+6.1}) [{}]          ",
                        st.left_stick[0],
                        st.left_stick[1],
                        st.right_stick[0],
                        st.right_stick[1],
                        st.left_trigger,
                        st.right_trigger,
                        st.gyro[0],
                        st.gyro[1],
                        st.gyro[2],
                        btns.join(" ")
                    );
                }
                thread::sleep(Duration::from_millis(50));
            }
            println!();
            let _ = dev.set_input_stream(false);
            dev.close();
        }
        "rumble" => {
            let ms: u64 = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(250);
            let dev = VaderDevice::open_first()?;
            dev.rumble(180, 180, 0, 0)?;
            thread::sleep(Duration::from_millis(ms));
            dev.rumble(0, 0, 0, 0)?;
            dev.close();
        }
        _ => {
            print!("{USAGE}");
            return Err(format!("unknown command: {cmd}").into());
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
