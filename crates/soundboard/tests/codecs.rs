use std::path::PathBuf;

#[test]
fn accepts_all_supported_formats_with_test_files() {
    let Some(directory) = std::env::var_os("OVFX_CODEC_FIXTURES") else {
        return;
    };
    let folder = PathBuf::from(directory);
    for extension in ["wav", "mp3", "ogg", "flac"] {
        let clip = soundboard::decode(&folder.join(format!("signal.{extension}"))).unwrap();
        assert!(clip.duration() > 500, "{extension}");
        assert!(
            clip.samples.iter().any(|sample| sample.abs() > 0.1),
            "{extension}"
        );
    }
}
