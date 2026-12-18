//! Janela "Importar do Chess.com".

use ic_import::source::{FetchProgress, TimeClass, UserGamesQuery};

use crate::i18n::Strings;

/// Período a importar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    /// Desde a última importação deste usuário (incremental).
    SinceLast,
    Months(usize),
    All,
}

/// Períodos fixos oferecidos.
const PERIODS: [Period; 5] = [
    Period::Months(1),
    Period::Months(3),
    Period::Months(6),
    Period::Months(12),
    Period::All,
];

/// Estado da janela.
#[derive(Debug)]
pub struct ChessComDialog {
    pub username: String,
    pub period: Period,
    /// Ritmos marcados, na ordem de [`TimeClass::ALL`].
    pub classes: [bool; 4],
    pub error: Option<String>,
    /// Última importação de `mark_user` (`"AAAA/MM"`), consultada na base.
    last_mark: Option<String>,
    mark_user: Option<String>,
}

impl ChessComDialog {
    pub fn new(username: Option<&str>) -> Self {
        Self {
            username: username.unwrap_or_default().to_owned(),
            period: Period::Months(3),
            classes: [true; 4],
            error: None,
            last_mark: None,
            mark_user: None,
        }
    }

    /// Usuário cuja marca de importação precisa ser consultada (se mudou).
    pub fn mark_needed(&self) -> Option<String> {
        let user = self.username.trim();
        (self.mark_user.as_deref() != Some(user)).then(|| user.to_owned())
    }

    /// Informa a marca da última importação do usuário atual.
    pub fn set_mark(&mut self, user: String, mark: Option<String>) {
        // Com uma marca, a importação incremental vira o padrão.
        if mark.is_some() && self.last_mark.is_none() {
            self.period = Period::SinceLast;
        }
        if mark.is_none() && self.period == Period::SinceLast {
            self.period = Period::Months(3);
        }
        self.last_mark = mark;
        self.mark_user = Some(user);
    }

    pub fn query(&self) -> UserGamesQuery {
        let all = self.classes.iter().all(|c| *c);
        let (months, since) = match self.period {
            Period::Months(n) => (Some(n), None),
            Period::All => (None, None),
            Period::SinceLast => (None, self.last_mark.clone()),
        };
        UserGamesQuery {
            username: self.username.trim().to_owned(),
            months,
            since,
            time_classes: if all {
                Vec::new()
            } else {
                TimeClass::ALL
                    .into_iter()
                    .zip(self.classes)
                    .filter_map(|(c, on)| on.then_some(c))
                    .collect()
            },
        }
    }
}

/// O que o usuário pediu na janela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChessComAction {
    Start,
    Cancel,
    Close,
    AddAccount,
}

fn period_label(tr: &Strings, period: Period, mark: Option<&str>) -> String {
    match period {
        Period::SinceLast => (tr.period_since_last)(mark.unwrap_or("?")),
        Period::Months(1) => tr.period_last_month.to_owned(),
        Period::Months(n) => (tr.period_months)(n),
        Period::All => tr.period_all.to_owned(),
    }
}

/// Situação da importação, para a janela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStatus {
    Idle,
    /// Em andamento; `None` até a lista de meses chegar.
    Running(Option<FetchProgress>),
}

/// Mostra a janela.
pub fn window(
    ctx: &egui::Context,
    tr: &Strings,
    dialog: &mut ChessComDialog,
    accounts: &[String],
    status: ImportStatus,
) -> Option<ChessComAction> {
    let mut action = None;
    let mut open = true;
    let running = matches!(status, ImportStatus::Running(_));
    egui::Window::new(tr.chess_com_title)
        .id(egui::Id::unique("chess_com_import"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.add_enabled_ui(!running, |ui| {
                if form(ui, tr, dialog, accounts) {
                    action = Some(ChessComAction::Start);
                }
            });
            let user = dialog.username.trim();
            let known = accounts.iter().any(|a| a.eq_ignore_ascii_case(user));
            if !running && !user.is_empty() && !known && ui.link(tr.add_to_my_accounts).clicked() {
                action = Some(ChessComAction::AddAccount);
            }
            if let Some(err) = &dialog.error {
                ui.colored_label(ui.visuals().error_fg_color, err);
            }
            ui.separator();
            if let Some(a) = footer(ui, tr, dialog, status) {
                action = Some(a);
            }
        });
    if !open {
        action = Some(if running {
            ChessComAction::Cancel
        } else {
            ChessComAction::Close
        });
    }
    action
}

/// Campos do formulário. Retorna `true` se o usuário apertou Enter no nome.
fn form(ui: &mut egui::Ui, tr: &Strings, dialog: &mut ChessComDialog, accounts: &[String]) -> bool {
    let mut submit = false;
    egui::Grid::new("chess_com_form")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr.username);
            ui.horizontal(|ui| {
                let edit =
                    ui.add(egui::TextEdit::singleline(&mut dialog.username).desired_width(180.0));
                submit = edit.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !dialog.username.trim().is_empty();
                if !accounts.is_empty() {
                    ui.menu_button("▼", |ui| {
                        for a in accounts {
                            if ui.button(a).clicked() {
                                dialog.username.clone_from(a);
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr.my_accounts_hint);
                }
            });
            ui.end_row();

            ui.label(tr.period);
            egui::ComboBox::from_id_salt("chess_com_period")
                .selected_text(period_label(tr, dialog.period, dialog.last_mark.as_deref()))
                .show_ui(ui, |ui| {
                    let mark = dialog.last_mark.clone();
                    let since = mark.as_ref().map(|_| Period::SinceLast);
                    for p in since.into_iter().chain(PERIODS) {
                        let label = period_label(tr, p, mark.as_deref());
                        ui.selectable_value(&mut dialog.period, p, label);
                    }
                });
            ui.end_row();

            ui.label(tr.time_control);
            ui.horizontal(|ui| {
                for (class, on) in TimeClass::ALL.into_iter().zip(&mut dialog.classes) {
                    ui.checkbox(on, tr.time_class(class));
                }
            });
            ui.end_row();
        });
    submit
}

/// Botões (ou barra de progresso, durante a importação).
fn footer(
    ui: &mut egui::Ui,
    tr: &Strings,
    dialog: &ChessComDialog,
    status: ImportStatus,
) -> Option<ChessComAction> {
    let mut action = None;
    match status {
        ImportStatus::Running(p) => {
            let (fraction, text) = match p {
                Some(p) if p.total > 0 => {
                    #[expect(clippy::cast_precision_loss, reason = "apenas exibição")]
                    let f = p.done as f32 / p.total as f32;
                    (f, (tr.import_progress)(p.done, p.total, p.games))
                }
                _ => (0.0, tr.import_connecting.to_owned()),
            };
            ui.add(egui::ProgressBar::new(fraction).text(text).animate(true));
            if ui.button(tr.cancel).clicked() {
                action = Some(ChessComAction::Cancel);
            }
        }
        ImportStatus::Idle => {
            ui.horizontal(|ui| {
                let can_start =
                    !dialog.username.trim().is_empty() && dialog.classes.iter().any(|c| *c);
                if ui
                    .add_enabled(can_start, egui::Button::new(tr.import))
                    .clicked()
                {
                    action = Some(ChessComAction::Start);
                }
                if ui.button(tr.close).clicked() {
                    action = Some(ChessComAction::Close);
                }
            });
        }
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_period_follows_the_mark() {
        let mut d = ChessComDialog::new(Some("pedro"));
        assert_eq!(d.mark_needed().as_deref(), Some("pedro"));
        d.set_mark("pedro".into(), Some("2025/02".into()));
        assert_eq!(d.mark_needed(), None);
        assert_eq!(d.period, Period::SinceLast);
        let q = d.query();
        assert_eq!((q.months, q.since.as_deref()), (None, Some("2025/02")));

        // Outro usuário, sem importações: volta ao padrão (nunca "todas").
        d.username = "outro".into();
        d.set_mark("outro".into(), None);
        assert_eq!(d.period, Period::Months(3));
    }

    #[test]
    fn query_omits_filter_when_all_classes_are_checked() {
        let mut d = ChessComDialog::new(Some(" pedro "));
        assert_eq!(d.query().username, "pedro");
        assert_eq!(d.query().time_classes.len(), 0);
        d.classes = [false, true, true, false];
        assert_eq!(d.query().time_classes, [TimeClass::Blitz, TimeClass::Rapid]);
    }
}
