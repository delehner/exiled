//! Usage events the shell can make on its own (change `usage-telemetry`): the time spent
//! in each view of the overlay.

use domain::telemetry::events::{AppView, MAX_SECS, TelemetryEvent};

/// Which view is open since when, so leaving it reports how long it was.
#[derive(Debug, Default)]
pub struct ViewClock {
    open: Option<(AppView, u64)>,
    /// The view open when the overlay was hidden: time while hidden is not time in a view.
    hidden: Option<AppView>,
}

impl ViewClock {
    /// A view was opened at `now` (unix seconds): the time in the previous one, then the
    /// opening. Opening the view already shown does nothing.
    pub fn opened(&mut self, now: u64, view: AppView) -> Vec<TelemetryEvent> {
        if self.open.is_some_and(|(v, _)| v == view) {
            return Vec::new();
        }
        if self.hidden == Some(view) {
            self.shown(now);
            return Vec::new();
        }
        self.hidden = None;
        let mut out = self.leave(now);
        out.push(TelemetryEvent::ViewOpened { view });
        self.open = Some((view, now));
        out
    }

    /// The overlay is closing (or telemetry stopped): the time in the open view.
    pub fn leave(&mut self, now: u64) -> Vec<TelemetryEvent> {
        let Some((view, since)) = self.open.take() else {
            return Vec::new();
        };
        let secs = u32::try_from(now.saturating_sub(since))
            .unwrap_or(MAX_SECS)
            .min(MAX_SECS);
        if secs == 0 {
            return Vec::new();
        }
        vec![TelemetryEvent::ViewTime { view, secs }]
    }

    /// The overlay was hidden: the time so far in the open view is reported and the clock
    /// stops until [`ViewClock::shown`].
    pub fn hidden(&mut self, now: u64) -> Vec<TelemetryEvent> {
        let view = self.open.map(|(v, _)| v);
        let out = self.leave(now);
        if view.is_some() {
            self.hidden = view;
        }
        out
    }

    /// The overlay is shown again: the same view's clock restarts (no new opening).
    pub fn shown(&mut self, now: u64) {
        if let Some(view) = self.hidden.take() {
            self.open = Some((view, now));
        }
    }

    /// Forgets the open view without reporting it.
    pub fn reset(&mut self) {
        self.open = None;
        self.hidden = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_in_a_view_is_reported_when_leaving_it() {
        let mut c = ViewClock::default();
        assert_eq!(
            c.opened(10, AppView::Price),
            [TelemetryEvent::ViewOpened {
                view: AppView::Price
            }]
        );
        assert!(c.opened(12, AppView::Price).is_empty());
        assert_eq!(
            c.opened(40, AppView::Craft),
            [
                TelemetryEvent::ViewTime {
                    view: AppView::Price,
                    secs: 30
                },
                TelemetryEvent::ViewOpened {
                    view: AppView::Craft
                }
            ]
        );
        assert_eq!(
            c.leave(100),
            [TelemetryEvent::ViewTime {
                view: AppView::Craft,
                secs: 60
            }]
        );
        assert!(c.leave(101).is_empty());
    }

    #[test]
    fn time_while_the_overlay_is_hidden_does_not_count() {
        let mut c = ViewClock::default();
        c.opened(0, AppView::Build);
        assert_eq!(
            c.hidden(20),
            [TelemetryEvent::ViewTime {
                view: AppView::Build,
                secs: 20
            }]
        );
        c.shown(500);
        // Shown again on the same view: no new opening, the clock restarts.
        assert!(c.opened(500, AppView::Build).is_empty());
        assert_eq!(
            c.leave(510),
            [TelemetryEvent::ViewTime {
                view: AppView::Build,
                secs: 10
            }]
        );
    }
}
