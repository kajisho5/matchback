//! DaVinciのようすを見る、送る、を画面と切り離して動かす。
use crate::desk::{Shared, Trouble};
use engine::resolve::{self, Order, Problem, To};
use engine::tools::Stop;
use std::path::PathBuf;
use std::sync::Arc;

/// いまのDaVinciのようすを見て、机に書いておく。見ている間に重ねて頼まれても、1回で済ませる。
pub fn look(app: &Arc<Shared>, desk: PathBuf) {
    let busy = app.change(|d| d.sending.is_some() || std::mem::replace(&mut d.looking, true));
    if busy {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let now = resolve::look(&desk);
        app.change(|d| (d.looking, d.davinci) = (false, Some(now)));
    });
}

pub fn send(app: &Arc<Shared>, to: To, audio: engine::export::Audio, layout: engine::export::Layout, expect: Option<String>, en: bool, desk: PathBuf) {
    let start = app.change(|d| {
        if d.sending.is_some() || d.update.installing {
            return None;
        }
        let (show, plan) = (d.show.clone()?, d.plan.clone()?);
        if let Err(message) = audio.check(&plan) {
            d.trouble = Some(Trouble::Export(message));
            return None;
        }
        d.sending = Some(resolve::Step::Asking);
        d.send_stop = Stop::default();
        (d.trouble, d.sent) = (None, None);
        Some((show, plan, d.send_stop.clone(), d.generation))
    });
    let Some((show, plan, stop, generation)) = start else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        let order = Order { show: &show, plan: &plan, audio, layout, to, expect, en, desk: &desk };
        crate::log::write(&format!("send: {to:?} {layout:?} {audio:?}"));
        let told = std::cell::Cell::new(None);
        let got = resolve::send(
            &order,
            &|s| {
                if told.replace(Some(s)) != Some(s) {
                    crate::log::write(&format!("send: {s:?}"));
                }
                app.change(|d| { if d.generation == generation { d.sending = Some(s) } })
            },
            &stop,
        );
        crate::log::write(&format!("send: {got:?}"));
        let now = resolve::look(&desk);
        app.change(|d| {
            if d.generation != generation { return }
            d.sending = None;
            d.davinci = Some(now);
            match got {
                Ok(s) => {
                    if let Some(message) = s.audio_warning.clone() {
                        d.trouble = Some(Trouble::Audio(message));
                    }
                    (d.sent, d.changed) = (Some(s), d.plan.as_deref() != Some(plan.as_ref()));
                }
                Err(Problem::Cancelled) => {}
                Err(p) => d.trouble = Some(Trouble::Send(p)),
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 送信中に問い合わせても確認中のままにしない() {
        let app = Shared::new();
        app.change(|d| d.sending = Some(resolve::Step::Loading));
        look(&app, PathBuf::new());
        assert!(!app.look().looking);
    }
}
