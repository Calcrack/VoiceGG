//! Runs the cable installer in the background and keeps its progress for the window.
use eframe::egui;
use std::sync::{Arc, Mutex};
use voicegg_windows::cable_setup::{self, Outcome, Step};

#[derive(Clone, Default)]
pub enum State {
    #[default]
    Idle,
    Working(Step),
    Done(Outcome),
}

#[derive(Default)]
pub struct Setup(Arc<Mutex<State>>);

impl Setup {
    pub fn state(&self) -> State {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn start(&self, ctx: egui::Context) {
        let shared = self.0.clone();
        let set = move |s| {
            *shared.lock().unwrap_or_else(|e| e.into_inner()) = s;
            ctx.request_repaint();
        };
        set(State::Working(Step::Downloading));
        std::thread::spawn(move || {
            let outcome = cable_setup::install(|step| set(State::Working(step)));
            set(State::Done(outcome));
        });
    }
}
