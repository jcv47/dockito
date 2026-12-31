//! Comunidad: contar un error o una idea. Dockito no manda nada: abre en el navegador el formulario de
//! GitHub ya lleno, y ahí la persona lo revisa y lo envía con su cuenta.

use super::{settings::*, toast, *};
use crate::query::encode;

/// Donde caben sin que la dirección pase de lo que acepta Windows (2.048), aunque cada letra ocupe el triple.
const MOST: usize = 500;
const TALL: f32 = 176.0;

thread_local! {
    /// Si es una idea, y lo escrito. Sobrevive a cambiar de pestaña y a cerrar los ajustes.
    static DRAFT: RefCell<(bool, String)> = const { RefCell::new((false, String::new())) };
}

#[derive(Clone, Copy, PartialEq)]
pub enum Say {
    Idea(bool),
    Send,
    Clear,
    /// Lo que han mandado los demás.
    Others,
}

fn repo() -> String {
    format!("https://github.com/{}/issues", update::REPO.unwrap_or("jcv47/dockito"))
}

/// El formulario de `.github/ISSUE_TEMPLATE`, lleno.
fn form(idea: bool, text: &str, system: &str) -> String {
    let title: String = text.chars().take(60).collect();
    format!("{}/new?template={}.yml&title={}&que={}&version={}", repo(), if idea { "idea" } else { "error" }, encode(&title), encode(text), encode(system))
}

fn system() -> String {
    format!("Dockito {} · {}", update::VERSION, crate::pc::windows())
}

/// Lo que se teclea o se pega. No hay cursor: se escribe y se borra por el final, y en GitHub se retoca.
pub fn typed(new: &str) {
    DRAFT.with_borrow_mut(|(_, t)| match new {
        "\u{8}" => _ = t.pop(),
        // Ctrl + Retroceso: la última palabra.
        "\u{7f}" => t.truncate(t.trim_end().rfind(' ').map_or(0, |i| i + 1)),
        _ => for c in new.chars().map(|c| if c.is_whitespace() { ' ' } else { c }) {
            if !c.is_control() && t.len() + c.len_utf8() <= MOST && !(c == ' ' && (t.is_empty() || t.ends_with(' '))) {
                t.push(c);
            }
        }
    });
}

pub fn run(act: Say) {
    match act {
        Say::Idea(idea) => DRAFT.with_borrow_mut(|d| d.0 = idea),
        Say::Clear => DRAFT.with_borrow_mut(|d| d.1.clear()),
        Say::Others => shell::open(&format!("{}?q=is%3Aissue+sort%3Areactions-desc", repo()), ""),
        Say::Send => {
            let (idea, text) = DRAFT.with_borrow(|d| (d.0, d.1.trim().to_string()));
            if !text.is_empty() {
                shell::open(&form(idea, &text, &system()), "");
            }
        }
    }
}

impl Ui<'_> {
    pub fn community(&mut self) {
        let (idea, text) = DRAFT.with_borrow(|d| d.clone());
        self.title(tr("Comunidad", "Community"));
        self.sorts(&[tr("Algo falla", "Something is wrong"), tr("Tengo una idea", "I have an idea")], idea as usize, |i| Do::Say(Say::Idea(i == 1)));
        let (x, w) = (SIDE + 24.0, W - SIDE - 48.0);
        self.zone(x, self.y, w, TALL, Do::Nothing);
        self.sheet(TALL);
        self.ring(x, self.y, w, TALL, 14.0, accent(), 0.9, 1.5);
        let s = self.s;
        let lines = |t: &str| toast::wrap(t, (w - 32.0) * s, usize::MAX, |t| shell::text(&[(t, 14.0 * s, 400)]).w as f32);
        let mut y = self.y + 22.0;
        if text.is_empty() {
            let hint = if idea {
                tr("¿Qué te gustaría que hiciera Dockito? Escribe aquí.", "What would you like Dockito to do? Type here.")
            } else {
                tr("¿Qué hiciste, qué pasó y qué esperabas? Escribe aquí.", "What did you do, what happened, what did you expect? Type here.")
            };
            self.text(hint, x + 16.0, y, 0.0, 14.0, 400, self.dim());
        } else {
            let all = lines(&format!("{text}|"));
            // Si no cabe, se ve el final.
            for l in &all[all.len().saturating_sub(7)..] {
                self.fit(l, x + 16.0, y, 0.0, 14.0, 400, self.fg, w - 32.0);
                y += 19.0;
            }
            self.button(tr("Borrar", "Clear"), x + w - 82.0, self.y + TALL - 20.0, 72.0, self.fg, Do::Say(Say::Clear));
        }
        let left = MOST - text.len();
        if left < 100 {
            self.text(&say!("Quedan {left}", "{left} left"), x + 16.0, self.y + TALL - 18.0, 0.0, 11.5, 400, self.dim());
        }
        self.y += TALL + 12.0;
        self.text(&say!("Se agrega: {}", "Added: {}", system()), x + 4.0, self.y + 6.0, 0.0, 12.0, 400, self.dim());
        self.y += 24.0;
        let ready = !text.trim().is_empty();
        let hot = self.zone(x, self.y, w, 36.0, Do::Say(Say::Send));
        self.fill(x, self.y, w, 36.0, 18.0, if ready { accent() } else { self.fg }, match (ready, hot) { (false, _) => 0.1, (_, true) => 0.88, _ => 1.0 });
        self.text(tr("Revisar y enviar en GitHub", "Review and Send on GitHub"), x + w / 2.0, self.y + 18.0, 0.5, 14.0, 600, if ready { 0xffffff } else { self.dim() });
        self.y += 54.0;
        for t in [
            tr("Se abre tu navegador con todo lleno: puedes cambiarlo y arrastrar capturas.", "Your browser opens with everything filled in: you can edit it and drop screenshots."),
            tr("Hace falta una cuenta gratis de GitHub. Lo que envíes será público: no pongas datos privados.", "You need a free GitHub account. What you send is public: leave out private details."),
        ] {
            self.fit(t, x + 4.0, self.y, 0.0, 12.0, 400, self.dim(), w - 8.0);
            self.y += 18.0;
        }
        self.y += 8.0;
        self.card(1);
        let cy = self.y + ROW / 2.0;
        self.text(tr("Lo que han mandado los demás", "What others have sent"), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
        self.text(tr("Si ya está, dale 👍: así se sabe qué es más urgente.", "If it is already there, give it a 👍: that shows what matters most."), SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
        self.button(tr("Ver", "Show"), W - 40.0 - 90.0, cy, 90.0, self.fg, Do::Say(Say::Others));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_report_still_opens() {
        typed(&"ñ&\n".repeat(400));
        let text = DRAFT.with_borrow(|d| d.1.clone());
        assert!(text.len() <= MOST && text.starts_with("ñ& ñ"));
        let url = form(true, &text, "Dockito 0.49.0 · Windows 11 25H2 (26200)");
        assert!(url.len() < 2048 && url.is_ascii() && url.contains("template=idea.yml") && !url.contains("ñ&"), "{}", url.len());
        typed("\u{7f}");
        assert!(DRAFT.with_borrow(|d| d.1.ends_with(' ')));
    }
}
