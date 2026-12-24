use super::*;

// FUNCTIONS:

#[test]
fn does_not_reply_to_recording_requests_before_the_monitor_starts() {
    let requests = [
        Request::StartRecording { name: None },
        Request::StopRecording,
    ];

    for request in requests {
        let response = answer_app_request(None, request);

        assert_eq!(response, reject_recording(RecordingError::NoReply));
    }
}

#[test]
fn rejects_an_invalid_recording_name() {
    let name = Some("первая\nвторая".to_owned());

    let response = answer_app_request(None, Request::StartRecording { name });

    assert_eq!(response, reject_recording(RecordingError::InvalidName));
}

#[test]
fn has_no_sample_before_the_monitor_starts() {
    let response = answer_app_request(None, Request::LatestSample);

    assert_eq!(response, Response::LatestSample { sample: None });
}
