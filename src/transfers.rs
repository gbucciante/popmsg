//! Finestra «Trasferimenti file»: una barra di avanzamento per ogni file
//! che stiamo scaricando o che un altro sta scaricando da noi.

use std::cell::RefCell;
use std::time::Instant;

use fltk::{
    app, button::Button, enums::{Align, Color, FrameType}, frame::Frame, group::{Flex, Pack, Scroll},
    misc::Progress, prelude::*, window::Window,
};

use crate::net::Upload;

/// Un evento di trasferimento: `up` = stiamo inviando.
#[derive(Debug, Clone)]
pub struct Ev {
    pub up: bool,
    pub t: Upload,
}

/// Da un thread di lavoro: inoltra al ciclo principale.
pub fn post(up: bool, t: Upload) {
    if let Some(tx) = crate::TX.get() {
        tx.send(crate::Msg::Transfer(Ev { up, t }));
        app::awake();
    }
}

struct Row {
    key: (bool, u64),
    group: Flex,
    title: Frame,
    bar: Progress,
    start: Instant,
    shown_after: bool,
    done: bool,
}

struct Ui {
    win: Window,
    pack: Pack,
    scroll: Scroll,
    rows: Vec<Row>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

const ROW_H: i32 = 52;
const MAX_ROWS: usize = 40;

fn build() -> Ui {
    let mut win = Window::default().with_size(480, 320).with_label("Trasferimenti file");
    win.make_resizable(true);
    let mut col = Flex::default_fill().column();
    col.set_margin(6);
    col.set_pad(4);
    let mut scroll = Scroll::default();
    scroll.set_type(fltk::group::ScrollType::Vertical);
    scroll.set_frame(FrameType::DownBox);
    scroll.set_color(Color::White);
    let mut pack = Pack::default().with_size(440, 10);
    pack.set_spacing(2);
    pack.end();
    scroll.end();
    let mut bottom = Flex::default().row();
    let mut empty = Frame::default().with_label("Le barre si aggiornano da sole; puoi chiudere la finestra.");
    empty.set_label_size(11);
    empty.set_align(Align::Inside | Align::Left);
    let mut clear = Button::default().with_label("Pulisci");
    clear.set_tooltip("Toglie dall'elenco i trasferimenti finiti");
    bottom.fixed(&clear, 80);
    bottom.end();
    col.fixed(&bottom, 26);
    col.end();
    win.end();
    win.set_icon(crate::ui::icon());
    win.set_callback(|w| w.hide());
    clear.set_callback(|_| {
        UI.with(|u| {
            if let Some(ui) = u.borrow_mut().as_mut() {
                let (done, keep): (Vec<Row>, Vec<Row>) = ui.rows.drain(..).partition(|r| r.done);
                for r in done {
                    ui.pack.remove(&r.group);
                    app::delete_widget(r.group);
                }
                ui.rows = keep;
                relayout(ui);
            }
        })
    });
    // la Pack segue la larghezza della finestra
    {
        let mut p = pack.clone();
        scroll.resize_callback(move |_, _, _, w, _| {
            p.set_size(w - 20, p.h());
        });
    }
    Ui { win, pack, scroll, rows: Vec::new() }
}

fn relayout(ui: &mut Ui) {
    let n = ui.rows.len() as i32;
    let w = ui.scroll.w() - 20;
    ui.pack.resize(ui.scroll.x() + 2, ui.scroll.y() + 2, w, (n * (ROW_H + 2)).max(10));
    ui.scroll.redraw();
}

/// Mostra la finestra (dal menu).
pub fn show() {
    UI.with(|u| {
        let mut b = u.borrow_mut();
        let ui = b.get_or_insert_with(build);
        if !ui.win.shown() {
            ui.win.clone().center_screen();
        }
        ui.win.show();
        relayout(ui);
    });
}

fn human(n: u64) -> String {
    let f = n as f64;
    if n < 1024 {
        format!("{n} B")
    } else if f < 1048576.0 {
        format!("{:.0} KB", f / 1024.0)
    } else if f < 1073741824.0 {
        format!("{:.1} MB", f / 1048576.0)
    } else {
        format!("{:.2} GB", f / 1073741824.0)
    }
}

/// Testo sotto la barra: percentuale, quantità, velocità.
pub fn describe(sent: u64, total: u64, secs: f64) -> String {
    let speed = if secs > 0.3 { format!("  ·  {}/s", human((sent as f64 / secs) as u64)) } else { String::new() };
    if total > 0 {
        let pct = (sent.min(total) * 100 / total.max(1)) as u32;
        format!("{pct}%  ·  {} di {}{speed}", human(sent), human(total))
    } else {
        format!("{}{speed}", human(sent))
    }
}

/// Nel ciclo principale: crea o aggiorna la riga del trasferimento.
pub fn on_event(ev: Ev) {
    UI.with(|u| {
        let mut b = u.borrow_mut();
        let ui = b.get_or_insert_with(build);
        let key = (ev.up, ev.t.id);
        let idx = match ui.rows.iter().position(|r| r.key == key) {
            Some(i) => i,
            None => {
                if ev.t.done.is_some() && ev.t.sent == 0 && !ui.win.shown() {
                    // finito subito (file vuoto o rifiutato): niente riga
                    if ev.t.done.as_ref().is_some_and(|r| r.is_ok()) {
                        return;
                    }
                }
                ui.pack.begin();
                let mut group = Flex::default().with_size(ui.pack.w(), ROW_H).column();
                group.set_margin(4);
                let mut title = Frame::default();
                title.set_align(Align::Inside | Align::Left | Align::Clip);
                title.set_label_size(12);
                let arrow = if ev.up { "↑ inviato a" } else { "↓ scaricato da" };
                title.set_label(&crate::ui::lbl(&format!("{}   ({arrow} {})", ev.t.name, ev.t.peer)));
                let mut bar = Progress::default();
                bar.set_minimum(0.0);
                bar.set_maximum(100.0);
                bar.set_selection_color(Color::from_rgb(60, 130, 220));
                bar.set_label_size(11);
                group.fixed(&title, 18);
                group.end();
                ui.pack.end();
                ui.rows.push(Row { key, group, title, bar, start: Instant::now(), shown_after: false, done: false });
                // tieni l'elenco corto: togli i più vecchi già finiti
                while ui.rows.len() > MAX_ROWS {
                    let Some(i) = ui.rows.iter().position(|r| r.done) else { break };
                    let r = ui.rows.remove(i);
                    ui.pack.remove(&r.group);
                    app::delete_widget(r.group);
                }
                relayout(ui);
                ui.rows.iter().position(|r| r.key == key).unwrap_or(0)
            }
        };
        let r = &mut ui.rows[idx];
        let secs = r.start.elapsed().as_secs_f64();
        match &ev.t.done {
            None => {
                let pct = if ev.t.total > 0 { ev.t.sent as f64 * 100.0 / ev.t.total as f64 } else { 0.0 };
                r.bar.set_value(pct.min(100.0));
                r.bar.set_label(&describe(ev.t.sent, ev.t.total, secs));
            }
            Some(Ok(())) => {
                r.done = true;
                r.bar.set_value(100.0);
                r.bar.set_selection_color(Color::from_rgb(60, 170, 80));
                r.bar.set_label(&format!("completato  ·  {}  ·  {:.0} s", human(ev.t.sent.max(ev.t.total)), secs.max(1.0)));
            }
            Some(Err(e)) => {
                r.done = true;
                r.bar.set_selection_color(Color::from_rgb(210, 60, 60));
                let first = e.lines().next().unwrap_or("").trim();
                let short: String = first.chars().take(60).collect();
                let more = if first.chars().count() > 60 || e.lines().count() > 1 { "…" } else { "" };
                r.bar.set_label(&crate::ui::lbl(&format!("non riuscito: {short}{more}")));
                r.bar.set_tooltip(&crate::ui::lbl(e));
                r.bar.set_value(100.0);
            }
        }
        // apri la finestra da sola per i trasferimenti che durano più di un secondo
        let long = ev.t.done.is_none() && secs > 1.0 && !r.shown_after;
        if long {
            r.shown_after = true;
        }
        r.title.redraw();
        r.bar.redraw();
        if long && !ui.win.shown() {
            ui.win.clone().center_screen();
            ui.win.show();
            relayout(ui);
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn testo_avanzamento() {
        assert_eq!(super::describe(512 * 1024, 1024 * 1024, 0.0), "50%  ·  512 KB di 1.0 MB");
        assert_eq!(super::describe(2048, 0, 2.0), "2 KB  ·  1 KB/s");
    }
}
