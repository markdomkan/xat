use super::*;

#[test]
fn a_big_photo_is_sent_reduced_with_its_real_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.jpg");
    image::RgbImage::new(3000, 1500).save(&path).unwrap();
    let o = prepare(&path).unwrap();
    let sent = image::load_from_memory(&o.data).unwrap();
    assert_eq!((sent.width(), sent.height()), (2560, 1280));
    assert_eq!((o.width, o.height), (2560, 1280));
}

#[test]
fn a_small_photo_is_sent_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small.jpg");
    image::RgbImage::new(300, 200).save(&path).unwrap();
    let o = prepare(&path).unwrap();
    assert_eq!(o.data, std::fs::read(&path).unwrap());
    assert_eq!((o.width, o.height), (300, 200));
}

#[test]
fn a_file_with_an_image_name_goes_as_a_document() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake.png");
    std::fs::write(&path, b"not an image").unwrap();
    assert_eq!(prepare(&path).unwrap().kind, MediaKind::Document);
}
