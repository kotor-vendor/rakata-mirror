//! Work that takes long enough for somebody to wonder whether it is happening.
//!
//! # A spinner on the drawing thread is not a spinner
//!
//! Unpacking a mod archive and walking the disk for installations both take
//! seconds, and the largest archive in the corpus measured takes minutes. Doing
//! either between frames stops the window repainting, so nothing drawn
//! beforehand animates, the divider stops moving, and the desktop offers to
//! kill the program. The indicator has to run while the work does, which means
//! the work is not on this thread.
//!
//! # One thread per job, taken back once
//!
//! No pool and no cancellation. These are things somebody asked for and is
//! waiting on, one at a time, and a job that has been started is a job whose
//! answer is still wanted. Dropping the handle leaves the thread to finish into
//! a channel nobody reads, which costs the unpack and no correctness.
//!
//! # A fraction where there is one, and elapsed time always
//!
//! An unpack knows how many bytes the archive claims and how many it has
//! written, so it shows a bar. Walking the disk for installations knows neither
//! and shows a spinner. Both show how long they have been running, which is
//! what distinguishes a large archive from a stuck one and is the question
//! somebody actually has by the second minute.
//!
//! # The fraction crosses threads through an integer
//!
//! Reported often and read once a frame, so a channel would queue thousands of
//! updates for the one that gets drawn. Two atomics hold the latest, and a
//! reader that misses some has lost nothing.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;
use egui::Context;

use rakata_patcher::Progress;

/// Where a running job leaves how far it has got, and where it is told to stop.
#[derive(Debug, Default)]
pub struct Reported {
    done: AtomicU64,
    total: AtomicU64,
    /// Set by the window, read by the job.
    stop: AtomicBool,
    /// Set by the job while it is somewhere it can still stop.
    ///
    /// An install writes into the game once its files are out of the archive,
    /// and a half done one is worse than a finished one. So the offer is
    /// withdrawn at that point rather than being taken and ignored.
    can_stop: AtomicBool,
}

impl Reported {
    /// Records how far along the job is.
    pub fn set(&self, progress: Progress) {
        // Relaxed on both: this is a number for a person to look at, and a
        // reader seeing a `done` from one update against a `total` from the
        // next is off by less than the bar can draw.
        self.total.store(progress.total, Ordering::Relaxed);
        self.done.store(progress.done, Ordering::Relaxed);
    }

    /// Says the job will act on a request to stop from here on.
    pub fn offer_to_stop(&self) {
        self.can_stop.store(true, Ordering::Relaxed);
    }

    /// Says it is past the point where stopping is possible.
    pub fn withdraw_the_offer(&self) {
        self.can_stop.store(false, Ordering::Relaxed);
    }

    /// Whether the job should carry on, which is what a report answers.
    pub fn keep_going(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }

    /// The latest it recorded.
    fn read(&self) -> Progress {
        Progress {
            done: self.done.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
        }
    }
}

/// A job running off the drawing thread.
pub struct Working<T> {
    /// What to say it is doing.
    what: String,
    /// When it started, for the elapsed time.
    since: Instant,
    /// Where the answer arrives.
    done: Receiver<T>,
    /// Whether the thread went away without sending.
    lost: bool,
    /// How far along it says it is, for a job that says.
    progress: Arc<Reported>,
}

impl<T: Send + 'static> Working<T> {
    /// Starts `job` on a thread of its own.
    ///
    /// `what` is shown while it runs, so it names the thing rather than the
    /// verb: a person reading it wants to know which archive.
    pub fn start(what: impl Into<String>, job: impl FnOnce() -> T + Send + 'static) -> Self {
        Self::start_reporting(what, |_| job())
    }

    /// The same, for a job that says how far along it is.
    ///
    /// The job is handed somewhere to leave that, and what it leaves is drawn
    /// as a bar. A job that never writes to it draws a spinner instead, so
    /// this is safe to use for work that only sometimes knows.
    pub fn start_reporting(
        what: impl Into<String>,
        job: impl FnOnce(Arc<Reported>) -> T + Send + 'static,
    ) -> Self {
        let (send, done) = mpsc::channel();
        let progress = Arc::new(Reported::default());
        let reporting = Arc::clone(&progress);
        std::thread::spawn(move || {
            // A closed channel means the caller stopped caring, which is not
            // worth reporting: the work is done either way.
            let _ = send.send(job(reporting));
        });
        Self {
            what: what.into(),
            since: Instant::now(),
            done,
            lost: false,
            progress,
        }
    }

    /// The answer, once there is one.
    ///
    /// `None` while it is still running, and also once the thread has gone
    /// without sending, which [`is_lost`](Self::is_lost) reports separately so
    /// a caller does not wait on it forever.
    pub fn finished(&mut self) -> Option<T> {
        match self.done.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.lost = true;
                None
            }
        }
    }

    /// Whether the thread ended without an answer, which a panic in the job
    /// would do.
    pub fn is_lost(&self) -> bool {
        self.lost
    }

    /// Asks the job to stop, if it is somewhere it can.
    fn ask_to_stop(&self) {
        self.progress.stop.store(true, Ordering::Relaxed);
    }

    /// Whether the job is somewhere it can still be stopped.
    fn can_be_stopped(&self) -> bool {
        self.progress.can_stop.load(Ordering::Relaxed)
            && !self.progress.stop.load(Ordering::Relaxed)
    }

    /// Whether it has been asked to stop and has not finished yet.
    fn is_stopping(&self) -> bool {
        self.progress.stop.load(Ordering::Relaxed)
    }

    /// How long it has been running.
    fn elapsed(&self) -> String {
        let seconds = self.since.elapsed().as_secs();
        match seconds {
            0..=59 => format!("{seconds}s"),
            _ => format!("{}m {}s", seconds / 60, seconds % 60),
        }
    }
}

/// Draws what is being worked on, over everything else.
///
/// A modal rather than a window, for the backdrop and for what it does to
/// clicks: every control underneath acts on a payload that is not open yet, and
/// the buttons that start these jobs would start a second one.
///
/// Asks for the next frame, since nothing else on screen is changing and
/// without it the elapsed time would only move when the pointer did.
pub fn render<T: Send + 'static>(ctx: &Context, working: &Working<T>) {
    ctx.request_repaint_after(std::time::Duration::from_millis(250));

    let progress = working.progress.read();
    egui::Modal::new(egui::Id::new("working")).show(ctx, |ui| {
        ui.set_min_width(340.0);
        match progress.fraction() {
            Some(fraction) => {
                ui.label(&working.what);
                ui.add(egui::ProgressBar::new(fraction).show_percentage());
                ui.horizontal(|ui| {
                    ui.weak(working.elapsed());
                    ui.weak(format!(
                        "{} of {}",
                        megabytes(progress.done),
                        megabytes(progress.total)
                    ));
                    // Right of the row, away from the reading. What is on the
                    // left is being watched; this is the one thing to press.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        stopping(ui, working);
                    });
                });
            }
            // A job that reports nothing, and an archive whose index claims
            // nothing. Both take time and neither can say how much is left.
            None => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.vertical(|ui| {
                        ui.label(&working.what);
                        ui.weak(working.elapsed());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        stopping(ui, working);
                    });
                });
            }
        }
    });
}

/// The offer to stop, while there is one.
///
/// Gone once the job is somewhere it cannot stop, rather than left there to be
/// pressed and ignored.
fn stopping<T: Send + 'static>(ui: &mut egui::Ui, working: &Working<T>) {
    if working.is_stopping() {
        ui.weak("Stopping...");
        return;
    }
    if !working.can_be_stopped() {
        return;
    }
    if ui.button("Stop").clicked() {
        working.ask_to_stop();
    }
}

/// A byte count in the unit somebody reads mod sizes in.
fn megabytes(bytes: u64) -> String {
    // Integer arithmetic, so the tenth shown is the tenth that was counted.
    let tenths = bytes / (1024 * 1024 / 10);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::Duration;

    /// The answer comes back, and not before the job has produced it.
    #[test]
    fn a_job_answers_once_it_is_done() {
        let (release, held) = mpsc::channel::<()>();
        let mut working = Working::start("unpacking a mod", move || {
            held.recv().expect("the test releases it");
            42_u32
        });

        assert_eq!(working.finished(), None, "it answered before it was done");
        release.send(()).expect("the job is waiting");

        let mut answer = None;
        for _ in 0..200 {
            answer = working.finished();
            if answer.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(answer, Some(42));
    }

    /// A job that panics is reported rather than waited on.
    ///
    /// The channel closes with nothing in it, which is indistinguishable from
    /// still running unless it is read for separately. A window that waits on
    /// it has to be closed by killing the program.
    #[test]
    fn a_job_that_dies_stops_being_waited_on() {
        let mut working = Working::<u32>::start("unpacking a mod", || panic!("in the job"));

        for _ in 0..200 {
            if working.finished().is_none() && working.is_lost() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("a dead job was still being waited on");
    }

    /// Long jobs read in minutes, since that is what the big archives take.
    #[test]
    fn elapsed_time_reads_in_the_unit_that_fits() {
        let working = Working::start("unpacking a mod", || ());
        assert_eq!(working.elapsed(), "0s");

        let long = Working::<()> {
            what: String::new(),
            since: Instant::now() - Duration::from_secs(125),
            done: mpsc::channel().1,
            lost: false,
            progress: Arc::new(Reported::default()),
        };
        assert_eq!(long.elapsed(), "2m 5s");
    }
}
