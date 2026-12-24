use super::*;

// CONSTANTS:

const CYRILLIC_LETTER: &str = "я";

// FUNCTIONS:

fn parse_text(text: &str) -> Result<Option<String>, RecordingError> {
    let name = RecordingName::parse(text)?;
    Ok(name.map(|name| name.as_str().to_owned()))
}

#[test]
fn trims_spaces_around_the_name() {
    assert_eq!(
        parse_text("  Рендер видео "),
        Ok(Some("Рендер видео".to_owned()))
    );
}

#[test]
fn treats_empty_and_blank_text_as_no_name() {
    assert_eq!(parse_text(""), Ok(None));
    assert_eq!(parse_text("   "), Ok(None));
}

#[test]
fn counts_the_name_limit_in_characters() {
    let longest = CYRILLIC_LETTER.repeat(RECORDING_NAME_CHARS_MAX);
    let too_long = CYRILLIC_LETTER.repeat(RECORDING_NAME_CHARS_MAX + 1);

    assert_eq!(parse_text(&longest), Ok(Some(longest.clone())));
    assert_eq!(parse_text(&too_long), Err(RecordingError::InvalidName));
}

#[test]
fn rejects_control_characters() {
    assert_eq!(
        parse_text("Рендер\u{7}видео"),
        Err(RecordingError::InvalidName)
    );
}

#[test]
fn limits_samples_to_the_time_after_the_start() {
    let recording = Recording {
        id: 1,
        name: None,
        started_at_ms: 1_000,
        ended_at_ms: None,
        end_reason: None,
    };

    assert_eq!(
        recording.sample_range(5_000),
        TimeRange {
            from_ms: 1_001,
            to_ms: 5_000,
        }
    );
    assert_eq!(recording.sample_range(500).to_ms, 1_000);
}
