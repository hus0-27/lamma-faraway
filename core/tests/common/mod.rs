//! Shared by the tests that feed Lamma odd input: a small, repeatable source of numbers
//! and text (xorshift). No dependency, and the same on every run, so a failure can be repeated.

#![allow(dead_code)]

pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.roll() % n.max(1) as u64) as usize
    }

    pub fn coin(&mut self) -> bool {
        self.roll() & 1 == 1
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }

    /// Text built from the pieces that readers look for, and from letters that take
    /// several bytes, so that a cut in the wrong place shows.
    pub fn text(&mut self, most: usize) -> String {
        const PIECES: &[&str] = &[
            "S01E02", "s1e", "E", "1x02", "x", "Season 1", "Episode", "ep", " - ", ".", "..", "_", " ", "[", "]", "(", ")", "(2019)", "2019", "1080p", "720p", "x264", "BluRay", ".mkv", ".mp4", ".srt",
            "00:01:02,500", "-->", "0:00", "1:2:3", ":", ",", "-", "99999999999999999999", "0", "1", "9", "\n", "\r\n", "\t", "#", "sex", "violence", "language", "skip", "mute", "blank", "=", ";", "|",
            "https://", "http://", "www.", "tiktok.com/@a/video/1", "youtu.be/", "?v=", "&", "%", "%E0%A4%A", "/", "\\", "<", ">", "\"", "'", "&amp;", "<title>", "</title>", "content=\"",
            "é", "ü", "ß", "م", "ر", "ح", "ب", "ا", "日", "本", "語", "🎬", "👋", "😂", "👨‍👩‍👧", "🇩🇿", "\u{202e}", "\u{200b}", "\u{200d}", "\u{feff}", "\u{301}", "\u{0}", "a", "B", "z",
        ];
        let mut text = String::new();
        for _ in 0..self.below(most) {
            text.push_str(PIECES[self.below(PIECES.len())]);
        }
        text
    }

    pub fn bytes(&mut self, most: usize) -> Vec<u8> {
        (0..self.below(most)).map(|_| self.roll() as u8).collect()
    }

    /// A time in a film, or something that is not one.
    pub fn seconds(&mut self) -> f64 {
        self.pick(&[f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, -0.0, 0.0, 1e-300, 1e300, f64::MAX, f64::MIN, 4.3e9, 9.3e18, 1.9e19, -9.3e18, 12.5, 61.0, 3600.0, 7199.9])
    }

    /// A count, a size or a number of a message: small ones, and the largest there are.
    pub fn count(&mut self) -> u64 {
        self.pick(&[0, 1, 2, 3, 7, 255, 256, 65_535, 65_536, u32::MAX as u64, u32::MAX as u64 + 1, i64::MAX as u64, i64::MAX as u64 + 1, u64::MAX - 1, u64::MAX])
    }

    /// A date as seconds since 1970: long ago, now, and far away.
    pub fn date(&mut self) -> i64 {
        self.pick(&[i64::MIN, i64::MIN + 1, -1, 0, 1, 1_798_000_000, 1_798_400_000, 4_102_444_800, i64::MAX - 1, i64::MAX])
    }
}
