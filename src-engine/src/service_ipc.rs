use crate::calibration::CalibrationStatus;
use crate::config::{ActivationInput, ActivationMode, AppConfig};
use crate::engine::EngineTelemetry;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

pub const SERVICE_ADDR: &str = "127.0.0.1:39471";

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", content = "data")]
pub enum ServiceRequest {
    Ping,
    GetConfig,
    UpdateConfig(AppConfig),
    ResetDefaults,
    ToggleEnabled,
    SetActivationInput(ActivationInput),
    SetActivationMode(ActivationMode),
    GetTelemetry,
    StartCalCenter,
    StartCalUp,
    GetCalStatus,
    ResetCal,
    GetHidHideDiag,
    DisableService,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "status", content = "data")]
pub enum ServiceResponse {
    Ok,
    Config(AppConfig),
    Bool(bool),
    Telemetry(EngineTelemetry),
    CalStatus(CalibrationStatus),
    Text(String),
    Err(String),
}

pub fn send_request(req: &ServiceRequest) -> Result<ServiceResponse, String> {
    let mut stream = TcpStream::connect_timeout(
        &SERVICE_ADDR.parse().unwrap(),
        Duration::from_millis(60),
    )
    .map_err(|e| format!("Service unreachable: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let mut line = serde_json::to_string(req).map_err(|e| e.to_string())?;
    line.push('\n');
    stream.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    reader.read_line(&mut resp_line).map_err(|e| e.to_string())?;
    serde_json::from_str::<ServiceResponse>(&resp_line).map_err(|e| e.to_string())
}

pub fn is_service_reachable() -> bool {
    matches!(send_request(&ServiceRequest::Ping), Ok(ServiceResponse::Ok))
}

