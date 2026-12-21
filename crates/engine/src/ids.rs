//! The counter behind the engine's session ids.

use commander_core::CommandError;

/// Hands out the session numbers of one kind of id: 1, 2, 3, never the same twice.
#[derive(Debug)]
pub(crate) struct IdCounter {
    next: u32,
}

/// A counter whose first number is 1, as `new`.
impl Default for IdCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl IdCounter {
    /// A counter whose first number is 1.
    pub(crate) fn new() -> Self {
        Self { next: 1 }
    }

    /// A counter about to hand out `next`, to test the end of the range.
    #[cfg(test)]
    pub(crate) fn starting_at(next: u32) -> Self {
        Self { next }
    }

    /// The next number; refuses (instead of wrapping and reusing one) when the numbers run out.
    pub(crate) fn next(&mut self) -> Result<u32, CommandError> {
        let id = self.next;
        self.next = id.checked_add(1).ok_or(CommandError::Internal)?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn the_id_counter_refuses_to_wrap() {
            let mut counter = IdCounter::starting_at(u32::MAX - 1);
            assert_eq!(counter.next(), Ok(u32::MAX - 1));
            assert_eq!(counter.next(), Err(CommandError::Internal));
            assert_eq!(counter.next(), Err(CommandError::Internal));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn counts_up_from_one() {
            let mut counter = IdCounter::new();
            assert_eq!((counter.next(), counter.next()), (Ok(1), Ok(2)));
        }
    }
}
