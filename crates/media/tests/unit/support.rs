//! What the tests beside it share.

pub(crate) fn gif(frames: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let palette = [0u8, 0, 0, 255, 255, 255];
        let mut encoder = gif::Encoder::new(&mut bytes, 4, 4, &palette).expect("starts");
        encoder.set_repeat(gif::Repeat::Infinite).expect("repeats");
        // A comment extension: metadata to leave out.
        encoder
            .write_raw_extension(gif::Extension::Comment.into(), &[b"made by a camera"])
            .expect("writes a comment");
        for index in 0..frames {
            let mut frame = gif::Frame {
                width: 4,
                height: 4,
                delay: 10,
                buffer: std::borrow::Cow::Owned(vec![(index % 2) as u8; 16]),
                ..gif::Frame::default()
            };
            frame.delay = 10;
            encoder.write_frame(&frame).expect("writes a frame");
        }
    }
    bytes
}
