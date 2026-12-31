use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};
use windows::Win32::UI::Input::XboxController::XINPUT_GAMEPAD;

pub struct VigemFeeder {
    target: Xbox360Wired<Client>,
}

impl VigemFeeder {
    pub fn connect() -> Result<Self, String> {
        let client = Client::connect()
            .map_err(|e| format!("Failed to connect to ViGEmBus driver: {e:?}"))?;
        let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
        target
            .plugin()
            .map_err(|e| format!("Failed to plug in virtual Xbox 360 controller: {e:?}"))?;
        target
            .wait_ready()
            .map_err(|e| format!("Virtual Xbox 360 controller did not become ready: {e:?}"))?;
        Ok(Self { target })
    }

    pub fn update(&mut self, gp: &XINPUT_GAMEPAD, output_rx: i16, output_ry: i16) -> Result<(), String> {
        let report = XGamepad {
            buttons: XButtons { raw: gp.wButtons.0 },
            left_trigger: gp.bLeftTrigger,
            right_trigger: gp.bRightTrigger,
            thumb_lx: gp.sThumbLX,
            thumb_ly: gp.sThumbLY,
            thumb_rx: output_rx,
            thumb_ry: output_ry,
        };
        self.target
            .update(&report)
            .map_err(|e| format!("ViGEm update failed: {e:?}"))
    }

    pub fn reset_neutral(&mut self) {
        let _ = self.target.update(&XGamepad::default());
    }
}

impl Drop for VigemFeeder {
    fn drop(&mut self) {
        self.reset_neutral();
        let _ = self.target.unplug();
    }
}
