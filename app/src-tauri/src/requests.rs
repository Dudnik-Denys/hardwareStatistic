#[cfg(test)]
mod tests;

use std::sync::{Arc, OnceLock};

use hwstat_core::ipc::protocol::{Request, RequestHandler, Response};
use hwstat_core::monitor::MonitorClient;
use hwstat_core::recording::{Recording, RecordingError};

use crate::commands::recordings::parse_recording_name;

// TYPES:

pub(crate) type ClientSlot = Arc<OnceLock<MonitorClient>>;

// FUNCTIONS:

pub(crate) fn create_request_handler(client_slot: ClientSlot) -> RequestHandler {
    Box::new(move |request| answer_app_request(client_slot.get(), request))
}

fn answer_app_request(client: Option<&MonitorClient>, request: Request) -> Response {
    match request {
        Request::LatestSample => Response::LatestSample {
            sample: client.and_then(MonitorClient::latest_sample),
        },
        Request::StartRecording { name } => start_named_recording(client, name.as_deref())
            .map_or_else(reject_recording, |recording| Response::RecordingStarted {
                recording,
            }),
        Request::StopRecording => require_client(client)
            .and_then(MonitorClient::stop_recording)
            .map_or_else(reject_recording, |recording| Response::RecordingStopped {
                recording,
            }),
    }
}

fn start_named_recording(
    client: Option<&MonitorClient>,
    name: Option<&str>,
) -> Result<Recording, RecordingError> {
    let name = parse_recording_name(name)?;
    require_client(client)?.start_recording(name)
}

fn require_client(client: Option<&MonitorClient>) -> Result<&MonitorClient, RecordingError> {
    client.ok_or(RecordingError::NoReply)
}

fn reject_recording(error: RecordingError) -> Response {
    Response::RecordingRejected { error }
}
