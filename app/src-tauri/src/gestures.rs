// SPDX-License-Identifier: GPL-3.0-or-later
//! Encoder gestures: hold the encoder and rotate to preview profiles, release to commit. A click without rotation
//! is a plain encoder press. Pure state, so the engine decides what previews and commits mean.

#[derive(Debug, Default)]
pub struct EncoderGesture {
    held: bool,
    /// Profile index being previewed, once the encoder turned while held.
    preview: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Release {
    /// No rotation while held: run the encoder-press actions.
    Click,
    /// Rotated while held: commit this profile.
    Commit(usize),
}

impl EncoderGesture {
    pub fn press(&mut self) {
        self.held = true;
        self.preview = None;
    }

    #[cfg(test)]
    fn is_held(&self) -> bool {
        self.held
    }

    /// While held, steps the preview from `current` (the active profile) and returns the profile to preview.
    /// Wraps around `count` profiles. Returns `None` when the encoder is not held.
    pub fn rotate(&mut self, delta: i8, current: usize, count: usize) -> Option<usize> {
        if !self.held || count == 0 {
            return None;
        }
        let from = self.preview.unwrap_or(current) as isize;
        let next = (from + delta as isize).rem_euclid(count as isize) as usize;
        self.preview = Some(next);
        Some(next)
    }

    /// Ends the gesture; `None` if the encoder was not held (e.g. pressed before the app connected).
    pub fn release(&mut self) -> Option<Release> {
        if !std::mem::take(&mut self.held) {
            return None;
        }
        Some(match self.preview.take() {
            Some(p) => Release::Commit(p),
            None => Release::Click,
        })
    }

    /// Abandons a gesture in progress, e.g. when the pad is unplugged mid-hold.
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_without_rotation() {
        let mut g = EncoderGesture::default();
        g.press();
        assert_eq!(g.release(), Some(Release::Click));
        assert_eq!(g.release(), None);
    }

    #[test]
    fn rotation_without_hold_is_not_a_gesture() {
        let mut g = EncoderGesture::default();
        assert_eq!(g.rotate(1, 0, 3), None);
    }

    #[test]
    fn hold_rotate_commits_and_wraps() {
        let mut g = EncoderGesture::default();
        g.press();
        assert_eq!(g.rotate(1, 1, 3), Some(2));
        assert_eq!(g.rotate(1, 1, 3), Some(0)); // wraps forward
        assert_eq!(g.rotate(-1, 1, 3), Some(2)); // and back
        assert_eq!(g.rotate(-1, 1, 3), Some(1));
        assert_eq!(g.release(), Some(Release::Commit(1)));
    }

    #[test]
    fn cancel_forgets_the_gesture() {
        let mut g = EncoderGesture::default();
        g.press();
        g.rotate(1, 0, 2);
        g.cancel();
        assert!(!g.is_held());
        assert_eq!(g.release(), None);
    }
}
