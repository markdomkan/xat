use super::*;

fn recording(samples: &[f32], rate: u32) -> Recording {
    Recording {
        samples: samples.to_vec(),
        rate,
    }
}

#[test]
fn another_rate_keeps_the_length() {
    let up = recording(&[0.0, 1.0, 0.0, 1.0], 4).at_rate(8);
    assert_eq!(up.samples, [0.0, 0.5, 1.0, 0.5, 0.0, 0.5, 1.0, 1.0]);
    assert_eq!((up.rate, up.seconds()), (8, 1.0));
    assert_eq!(up.at_rate(4), recording(&[0.0, 1.0, 0.0, 1.0], 4));
}

#[test]
fn a_recording_goes_on_with_another_microphone() {
    let mut note = recording(&[0.5; 4], 4);
    note.append(recording(&[0.5; 16], 8));
    assert_eq!(note, recording(&[0.5; 12], 4));
    assert_eq!(note.seconds(), 3.0);
}

#[test]
fn nothing_has_no_length() {
    let nothing = recording(&[], 8).at_rate(4);
    assert_eq!((nothing.rate, nothing.seconds()), (4, 0.0));
}
