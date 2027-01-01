use std::fmt;

#[derive(Debug, Clone)]
pub enum VaderError {
    NotFound,
    OpenFailed(String),
    WriteFailed(String),
    NoReply(u8),
    TransferStalled {
        command: u8,
        received: usize,
        expected: usize,
    },
    ForbiddenCommand(u8),
    Disconnected,
    UnsupportedLayout(String),
    VerificationFailed(String),
    InvalidArgument(String),
    Io(String),
}

impl fmt::Display for VaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaderError::NotFound => write!(
                f,
                "No Flydigi Vader 5 Pro found. Plug in the 2.4 GHz receiver or a USB-C cable and switch the controller on."
            ),
            VaderError::OpenFailed(msg) => {
                write!(f, "Could not open the controller's configuration interface ({msg}).")
            }
            VaderError::WriteFailed(msg) => write!(f, "Sending to the controller failed ({msg})."),
            VaderError::NoReply(cmd) => {
                write!(f, "The controller did not answer command 0x{cmd:02X}.")
            }
            VaderError::TransferStalled {
                command,
                received,
                expected,
            } => write!(
                f,
                "Transfer 0x{command:02X} stalled after {received} of {expected} packets."
            ),
            VaderError::ForbiddenCommand(cmd) => write!(
                f,
                "Command 0x{cmd:02X} is blocked because it can wipe or brick the controller."
            ),
            VaderError::Disconnected => write!(f, "The controller was disconnected."),
            VaderError::UnsupportedLayout(msg) => write!(f, "{msg}"),
            VaderError::VerificationFailed(msg) => {
                write!(f, "Read-back did not match what was written: {msg}")
            }
            VaderError::InvalidArgument(msg) => write!(f, "{msg}"),
            VaderError::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for VaderError {}

impl From<std::io::Error> for VaderError {
    fn from(err: std::io::Error) -> Self {
        VaderError::Io(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, VaderError>;
