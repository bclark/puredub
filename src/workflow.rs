#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Identify,
    Levels,
    Output,
    Record,
    Review,
    Save,
}
impl Step {
    pub const ALL: [Self; 6] = [
        Self::Identify,
        Self::Levels,
        Self::Output,
        Self::Record,
        Self::Review,
        Self::Save,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Identify => "1. Identify",
            Self::Levels => "2. Set levels",
            Self::Output => "3. Choose output",
            Self::Record => "4. Record",
            Self::Review => "5. Review tracks",
            Self::Save => "6. Validate & save",
        }
    }
    pub fn next(self, existing: bool) -> Option<Self> {
        match self {
            Self::Identify => Some(if existing { Self::Output } else { Self::Levels }),
            Self::Levels => Some(Self::Output),
            Self::Output => Some(if existing { Self::Review } else { Self::Record }),
            Self::Review => Some(Self::Save),
            Self::Record | Self::Save => None,
        }
    }
    pub fn back(self, existing: bool) -> Option<Self> {
        match self {
            Self::Identify => None,
            Self::Levels => Some(Self::Identify),
            Self::Output => Some(if existing {
                Self::Identify
            } else {
                Self::Levels
            }),
            Self::Record => Some(Self::Output),
            Self::Review => Some(if existing { Self::Output } else { Self::Record }),
            Self::Save => Some(Self::Review),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imported_audio_skips_capture_and_back_preserves_the_route() {
        assert_eq!(Step::Identify.next(true), Some(Step::Output));
        assert_eq!(Step::Output.next(true), Some(Step::Review));
        assert_eq!(Step::Review.back(true), Some(Step::Output));
        assert_eq!(Step::Identify.next(false), Some(Step::Levels));
        assert_eq!(Step::Levels.next(false), Some(Step::Output));
        assert_eq!(Step::Output.next(false), Some(Step::Record));
        assert_eq!(Step::Review.next(true), Some(Step::Save));
        assert_eq!(Step::Review.next(false), Some(Step::Save));
        assert_eq!(Step::Save.back(true), Some(Step::Review));
        assert_eq!(Step::Save.back(false), Some(Step::Review));
        assert_eq!(Step::Save.next(false), None);
    }
}
