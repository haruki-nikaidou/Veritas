//! What a download does to the ratio of a tracker account.

/// What an account uploaded and downloaded so far, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Traffic {
    pub uploaded: u64,
    pub downloaded: u64,
}

impl Traffic {
    /// `None` while nothing was downloaded: such a ratio is above every
    /// mark.
    pub fn ratio(self) -> Option<f64> {
        (self.downloaded > 0).then(|| self.uploaded as f64 / self.downloaded as f64)
    }
}

/// The ratios a download should not take an account below, ascending.
pub const RATIO_MARKS: [f64; 3] = [1.0, 3.0, 5.0];

/// The ratio before and after a download.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forecast {
    pub before: Option<f64>,
    pub after: Option<f64>,
    /// The lowest of [`RATIO_MARKS`] the ratio is above now and below after.
    pub falls_below: Option<f64>,
}

/// The ratio once `counted_bytes` more count as downloaded.
pub fn forecast(traffic: Traffic, counted_bytes: u64) -> Forecast {
    let before = traffic.ratio();
    let after = Traffic {
        downloaded: traffic.downloaded.saturating_add(counted_bytes),
        ..traffic
    }
    .ratio();
    let falls_below = RATIO_MARKS.into_iter().find(|mark| {
        before.is_none_or(|before| before > *mark) && after.is_some_and(|after| after < *mark)
    });
    Forecast {
        before,
        after,
        falls_below,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn falls_below(uploaded: u64, downloaded: u64, counted_bytes: u64) -> Option<f64> {
        let traffic = Traffic {
            uploaded,
            downloaded,
        };
        forecast(traffic, counted_bytes).falls_below
    }

    #[test]
    fn the_lowest_mark_that_is_crossed_is_named() {
        // 2.5 to 0.83, 4.0 to 2.67, 6.0 to 4.0, 6.0 to 0.9.
        assert_eq!(falls_below(250, 100, 200), Some(1.0));
        assert_eq!(falls_below(400, 100, 50), Some(3.0));
        assert_eq!(falls_below(600, 100, 50), Some(5.0));
        assert_eq!(falls_below(600, 100, 567), Some(1.0));
    }

    #[test]
    fn a_ratio_on_a_mark_is_neither_above_nor_below_it() {
        assert_eq!(falls_below(100, 100, 100), None);
        assert_eq!(falls_below(200, 100, 100), None);
    }

    #[test]
    fn an_account_that_downloaded_nothing_is_above_every_mark() {
        assert_eq!(falls_below(100, 0, 200), Some(1.0));
        assert_eq!(falls_below(100, 0, 0), None);
    }

    #[test]
    fn a_free_download_changes_nothing() {
        let traffic = Traffic {
            uploaded: 250,
            downloaded: 100,
        };
        let forecast = forecast(traffic, 0);
        assert_eq!(forecast.before, forecast.after);
        assert_eq!(forecast.falls_below, None);
    }
}
