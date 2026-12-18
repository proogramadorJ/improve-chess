//! Janela "Minhas contas": usuários e nomes que identificam as partidas do usuário.

use ic_core::PlayerProfile;

use crate::i18n::Strings;

/// Campos de texto para adicionar novos itens.
#[derive(Debug, Default)]
pub struct AccountsDialog {
    chess_com: String,
    lichess: String,
    name: String,
}

/// Mostra a janela. Retorna `true` se algo mudou (para salvar a configuração).
pub fn window(
    ctx: &egui::Context,
    tr: &Strings,
    open: &mut bool,
    dialog: &mut AccountsDialog,
    profile: &mut PlayerProfile,
    orient_to_me: &mut bool,
) -> bool {
    let mut changed = false;
    let mut keep_open = *open;
    egui::Window::new(tr.accounts_title)
        .id(egui::Id::unique("accounts_window"))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(tr.accounts_intro);
            ui.add_space(6.0);
            changed |= list(
                ui,
                tr,
                "chess_com",
                tr.accounts_chess_com,
                "",
                &mut profile.chess_com,
                &mut dialog.chess_com,
            );
            changed |= list(
                ui,
                tr,
                "lichess",
                tr.accounts_lichess,
                "",
                &mut profile.lichess,
                &mut dialog.lichess,
            );
            changed |= list(
                ui,
                tr,
                "names",
                tr.accounts_names,
                tr.accounts_names_hint,
                &mut profile.names,
                &mut dialog.name,
            );
            ui.separator();
            changed |= ui.checkbox(orient_to_me, tr.orient_to_me).changed();
            ui.add_space(4.0);
            if ui.button(tr.close).clicked() {
                *open = false;
            }
        });
    if !keep_open {
        *open = false;
    }
    changed
}

/// Lista editável: itens com botão de remover e um campo para adicionar.
fn list(
    ui: &mut egui::Ui,
    tr: &Strings,
    key: &str,
    title: &str,
    hint: &str,
    items: &mut Vec<String>,
    new_item: &mut String,
) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new(title).strong());
    ui.indent(key, |ui| {
        if items.is_empty() {
            ui.weak(tr.accounts_none);
        }
        let mut remove = None;
        for (i, item) in items.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button("×").on_hover_text(tr.remove).clicked() {
                    remove = Some(i);
                }
                ui.label(item);
            });
        }
        if let Some(i) = remove {
            items.remove(i);
            changed = true;
        }
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(new_item)
                    .hint_text(hint)
                    .desired_width(220.0),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(tr.add).clicked() || enter) && add_unique(items, new_item) {
                new_item.clear();
                changed = true;
            }
        });
    });
    ui.add_space(6.0);
    changed
}

/// Adiciona `value` (sem espaços nas pontas) se não estiver vazio nem repetido.
pub fn add_unique(items: &mut Vec<String>, value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || items.iter().any(|i| i.eq_ignore_ascii_case(value)) {
        return false;
    }
    items.push(value.to_owned());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_unique_ignores_blank_and_duplicates() {
        let mut v = Vec::new();
        assert!(add_unique(&mut v, " Pedro "));
        assert!(!add_unique(&mut v, "pedro"));
        assert!(!add_unique(&mut v, "  "));
        assert_eq!(v, ["Pedro"]);
    }
}
