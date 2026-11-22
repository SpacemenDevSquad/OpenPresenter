//! What should be on screen: the current slide, and whether it is cleared
//! or blacked out.
//!
//! Pure state with no windowing or GPU code, so every key's behavior is
//! easy to test.

/// What the audience should see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The slide at this index.
    Slide(usize),
    /// Text cleared. In Phase 1 there is no background, so this looks the
    /// same as [`Screen::Black`].
    Clear,
    /// Everything off.
    Black,
}

/// Position in the slide list plus what is on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    slide_count: usize,
    current: usize,
    screen: Screen,
}

impl Show {
    /// Starts on the first slide, showing it. `slide_count` must be at least 1.
    pub fn new(slide_count: usize) -> Self {
        debug_assert!(slide_count > 0, "a show needs at least one slide");
        Self {
            slide_count,
            current: 0,
            screen: Screen::Slide(0),
        }
    }

    /// What should be on screen now.
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Moves to the next slide and shows it. From clear or black this also
    /// moves forward, like turning a page. Does nothing on the last slide.
    pub fn next(&mut self) {
        if self.current + 1 < self.slide_count {
            self.current += 1;
            self.screen = Screen::Slide(self.current);
        }
    }

    /// Moves to the previous slide and shows it. Does nothing on the first
    /// slide.
    pub fn previous(&mut self) {
        if self.current > 0 {
            self.current -= 1;
            self.screen = Screen::Slide(self.current);
        }
    }

    /// Clears the text, or brings the current slide back if already cleared.
    pub fn toggle_clear(&mut self) {
        self.screen = match self.screen {
            Screen::Clear => Screen::Slide(self.current),
            _ => Screen::Clear,
        };
    }

    /// Blacks out the screen, or brings the current slide back if already
    /// black.
    pub fn toggle_black(&mut self) {
        self.screen = match self.screen {
            Screen::Black => Screen::Slide(self.current),
            _ => Screen::Black,
        };
    }

    /// Slides worth having drawn ahead of time, most urgent first: the
    /// current one, then the next, then the previous.
    pub fn slides_to_prepare(&self) -> impl Iterator<Item = usize> + use<> {
        let current = self.current;
        let next = (current + 1 < self.slide_count).then_some(current + 1);
        let previous = current.checked_sub(1);
        std::iter::once(current).chain(next).chain(previous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_on_first_slide() {
        let show = Show::new(3);
        assert_eq!(show.screen(), Screen::Slide(0));
    }

    #[test]
    fn next_and_previous_stop_at_the_ends() {
        let mut show = Show::new(2);
        show.previous();
        assert_eq!(show.screen(), Screen::Slide(0));
        show.next();
        assert_eq!(show.screen(), Screen::Slide(1));
        show.next();
        assert_eq!(show.screen(), Screen::Slide(1));
        show.previous();
        assert_eq!(show.screen(), Screen::Slide(0));
    }

    #[test]
    fn clear_and_black_toggle_back_to_the_same_slide() {
        let mut show = Show::new(3);
        show.next();
        show.toggle_clear();
        assert_eq!(show.screen(), Screen::Clear);
        show.toggle_clear();
        assert_eq!(show.screen(), Screen::Slide(1));
        show.toggle_black();
        assert_eq!(show.screen(), Screen::Black);
        show.toggle_black();
        assert_eq!(show.screen(), Screen::Slide(1));
    }

    #[test]
    fn black_while_cleared_goes_black_and_back_to_the_slide() {
        let mut show = Show::new(3);
        show.toggle_clear();
        show.toggle_black();
        assert_eq!(show.screen(), Screen::Black);
        show.toggle_black();
        assert_eq!(show.screen(), Screen::Slide(0));
    }

    #[test]
    fn next_from_clear_moves_forward_and_shows() {
        let mut show = Show::new(3);
        show.toggle_clear();
        show.next();
        assert_eq!(show.screen(), Screen::Slide(1));
    }

    #[test]
    fn next_on_last_slide_while_black_stays_black() {
        let mut show = Show::new(1);
        show.toggle_black();
        show.next();
        assert_eq!(show.screen(), Screen::Black);
    }

    #[test]
    fn prepares_current_then_neighbours() {
        let mut show = Show::new(3);
        assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [0, 1]);
        show.next();
        assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [1, 2, 0]);
        show.next();
        assert_eq!(show.slides_to_prepare().collect::<Vec<_>>(), [2, 1]);
    }
}
