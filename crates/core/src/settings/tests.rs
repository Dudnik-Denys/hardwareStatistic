use super::*;

// FUNCTIONS:

fn create_settings(hours: u32) -> Settings {
    Settings {
        auto_stop: AutoStop {
            is_enabled: true,
            hours,
        },
    }
}

#[test]
fn stops_after_the_default_term_unless_changed() {
    let auto_stop = Settings::default().auto_stop;

    assert!(auto_stop.is_enabled);
    assert_eq!(auto_stop.hours, AUTO_STOP_HOURS_DEFAULT);
}

#[test]
fn accepts_hours_only_within_bounds() {
    let rejected = Err(RecordingError::InvalidSettings);

    assert_eq!(
        create_settings(AUTO_STOP_HOURS_MIN - 1).validate(),
        rejected
    );
    assert_eq!(create_settings(AUTO_STOP_HOURS_MIN).validate(), Ok(()));
    assert_eq!(create_settings(AUTO_STOP_HOURS_MAX).validate(), Ok(()));
    assert_eq!(
        create_settings(AUTO_STOP_HOURS_MAX + 1).validate(),
        rejected
    );
}

#[test]
fn counts_time_as_up_exactly_at_the_term() {
    let auto_stop = create_settings(AUTO_STOP_HOURS_MIN).auto_stop;

    assert!(!auto_stop.is_time_up(MILLIS_PER_HOUR - 1));
    assert!(auto_stop.is_time_up(MILLIS_PER_HOUR));
}

#[test]
fn never_counts_time_as_up_when_disabled() {
    let auto_stop = AutoStop {
        is_enabled: false,
        hours: AUTO_STOP_HOURS_MIN,
    };

    assert!(!auto_stop.is_time_up(i64::MAX));
}
