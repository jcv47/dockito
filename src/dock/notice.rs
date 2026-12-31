//! Los mensajes con botones ("¿Mandar a la Papelera?", "No se pudo…"), de cristal. Hacen lo mismo que los de
//! Windows y se piden igual: no vuelven hasta que se contesta, y la ventana de donde salen espera.

use super::{liquid::{AIR, behind, crystal}, pop::Style, settings::{Do, Texts}, toast, top::Pane, *};
use windows::Win32::{System::Diagnostics::Debug::MessageBeep, UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus}};

const W: f32 = 372.0;
const PAD: f32 = 24.0;
const TOP: f32 = 92.0;
const BUTTON: f32 = 34.0;

type Button = (&'static str, MESSAGEBOX_RESULT);

/// Los botones, primero el que responde a Intro, y lo que significa Escape.
fn buttons(style: MESSAGEBOX_STYLE) -> (Vec<Button>, MESSAGEBOX_RESULT) {
    let cancel = (tr("Cancelar", "Cancel"), IDCANCEL);
    match MESSAGEBOX_STYLE(style.0 & 0xf) {
        MB_OKCANCEL => (vec![(tr("Aceptar", "OK"), IDOK), cancel], IDCANCEL),
        MB_YESNOCANCEL => (vec![(tr("Sí", "Yes"), IDYES), ("No", IDNO), cancel], IDCANCEL),
        _ => (vec![(tr("Entendido", "OK"), IDOK)], IDOK),
    }
}

/// Título y párrafos. Sin un título aparte, lo es la primera frase.
fn split(text: &str) -> (String, Vec<String>) {
    let mut parts = text.split('\n').map(str::trim).filter(|p| !p.is_empty()).map(String::from);
    let mut head = parts.next().unwrap_or_default();
    let mut body: Vec<String> = parts.collect();
    if !head.ends_with('?') && let Some(i) = head.find(". ") {
        body.insert(0, head[i + 2..].into());
        head.truncate(i + 1);
    }
    // Una ruta larga no tiene espacios donde partirse.
    let cut = |t: &str| t.split(' ').map(|w| w.chars().collect::<Vec<_>>().chunks(40).map(String::from_iter).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(" ");
    (cut(&head), body.iter().map(|b| cut(b)).collect())
}

pub fn ask(owner: Option<HWND>, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    show(owner, text, style).unwrap_or_else(|| unsafe { MessageBoxW(owner, PCWSTR(wide(text).as_ptr()), w!("Dockito"), style | MB_SETFOREGROUND) })
}

/// Nada si no se pudo crear la ventana: entonces sale el de Windows.
fn show(owner: Option<HWND>, text: &str, style: MESSAGEBOX_STYLE) -> Option<MESSAGEBOX_RESULT> {
    let owner = owner.filter(|h| !h.is_invalid());
    let mut r = RECT::default();
    let middle = owner.filter(|h| unsafe { GetWindowRect(*h, &mut r) }.is_ok()).map(|_| POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
    let s = Style::new(middle.unwrap_or_else(pop::cursor));
    let d = s.dpi;
    let (list, escape) = buttons(style);
    let (head, body) = split(text);
    let mut texts = Texts::new();
    let wrap = |t: &str, size: f32, weight: i32| toast::wrap(t, (W - 2.0 * PAD) * d, 9, |t| shell::text(&[(t, size * d, weight)]).w as f32);
    let head = wrap(&head, 15.0, 600);
    let body: Vec<_> = body.iter().map(|b| wrap(b, 12.5, 400)).collect();
    let tall = TOP + head.len() as f32 * 20.0 + body.iter().map(|b| b.len() as f32 * 17.0 + 8.0).sum::<f32>() + 20.0 + BUTTON + 18.0;
    let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((tall + 2.0 * AIR) * d) as i32 };
    let c = middle.unwrap_or(POINT { x: (s.scr.left + s.scr.right) / 2, y: (s.scr.top + s.scr.bottom) / 2 });
    let at = POINT { x: (c.x - size.cx / 2).min(s.scr.right - size.cx).max(s.scr.left), y: (c.y - size.cy / 2).min(s.scr.bottom - size.cy).max(s.scr.top) };
    let mut liquid = behind(&s.cfg, s.tint, d, s.scr, at, size);
    let mut pane = Pane::new(w!("DockitoMensaje"), size.cx as f32, size.cy as f32)?;
    (pane.alpha, pane.fades, pane.lingers) = (0.0, true, true);
    let logo = std::env::current_exe().ok().and_then(|me| shell::exe_icon(&me.to_string_lossy(), (52.0 * d) as i32));
    let l = crystal(&s.cfg, s.tint, d);
    // Sobre cualquier cosa y siempre legible.
    let lens = Lens { opacity: l.opacity.max(0.82), ..l };
    let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (tall * d).round() };
    let before = unsafe { GetForegroundWindow() };
    unsafe {
        // Lo que leen en voz alta los lectores de pantalla.
        let _ = SetWindowTextW(pane.hwnd, &HSTRING::from(text));
        if let Some(o) = owner {
            let _ = EnableWindow(o, false);
        }
        let _ = MessageBeep(MESSAGEBOX_STYLE(style.0 & 0xf0));
        SetTimer(Some(pane.hwnd), 1, 15, None);
    }
    let (mut on, mut down, mut answer) = (0, None, None);
    let mut msg = MSG::default();
    let mut born = true;
    while answer.is_none() {
        let was = pane.alpha;
        pane.alpha = (was + 0.15).min(1.0);
        if pane.dirty {
            pane.paint(&s.cfg, d, &mut texts, ink(s.tint), at, i32::MAX, |ui| {
                liquid.draw(&mut ui.c, at, vec![card], s.cfg.glass[0] * d, lens);
                let mid = AIR + W / 2.0;
                if let Some(i) = &logo {
                    let r = ui.px(mid - 26.0, AIR + 22.0, 52.0, 52.0);
                    ui.c.image(i, r, 1.0);
                }
                let mut y = AIR + TOP;
                for t in &head {
                    ui.fit(t, mid, y + 10.0, 0.5, 15.0, 600, ui.fg, W - PAD);
                    y += 20.0;
                }
                for b in &body {
                    y += 8.0;
                    for t in b {
                        ui.fit(t, mid, y + 8.5, 0.5, 12.5, 400, ui.dim(), W - PAD);
                        y += 17.0;
                    }
                }
                y += 20.0;
                let w = (W - 2.0 * PAD - 10.0 * (list.len() - 1) as f32) / list.len() as f32;
                // Como en el Mac: el principal, a la derecha.
                for (i, b) in list.iter().enumerate() {
                    let x = AIR + W - PAD - w - i as f32 * (w + 10.0);
                    let hot = ui.zone(x, y, w, BUTTON, Do::Guide(Some(i)));
                    let main = i == on;
                    ui.fill(x, y, w, BUTTON, BUTTON / 2.0, if main { accent() } else { ui.fg }, if main { if hot { 0.88 } else { 1.0 } } else if hot { 0.24 } else { 0.13 });
                    ui.text(b.0, x + w / 2.0, y + BUTTON / 2.0, 0.5, 13.0, 400, if main { 0xffffff } else { ui.fg });
                }
            });
        } else if !pane.ease() && was < 1.0 {
            pane.show(at, size.cy);
        }
        if std::mem::take(&mut born) {
            unsafe {
                let _ = SetForegroundWindow(pane.hwnd);
                let _ = SetFocus(Some(pane.hwnd));
            }
        }
        if !unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            unsafe { PostQuitMessage(msg.wParam.0 as i32) };
            break;
        }
        let hit = |p: &Pane| match p.hit() { Some((_, Do::Guide(i))) => i, _ => None };
        // Un clic en la ventana que espera se queda con el teclado: las teclas son siempre de aquí.
        if msg.message != WM_TIMER && msg.message != WM_MOUSEMOVE { use std::io::Write; let _ = std::fs::OpenOptions::new().create(true).append(true).open(shell::dir().join("mensajes.log")).map(|mut f| writeln!(f, "{:x} {} {} foco {}", msg.message, msg.wParam.0, if msg.hwnd == pane.hwnd { "suyo" } else { "otro" }, unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() == pane.hwnd })); }
        // Sin el foco llegan como si llevaran Alt, pero sin Alt.
        let key = msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN && msg.lParam.0 & (1 << 29) == 0;
        if msg.hwnd != pane.hwnd && !key {
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            continue;
        }
        match msg.message {
            _ if key => match VIRTUAL_KEY(msg.wParam.0 as u16) {
                VK_ESCAPE => answer = Some(escape),
                // La que quedó hundida al abrir no contesta.
                VK_RETURN | VK_SPACE if msg.lParam.0 & (1 << 30) == 0 => answer = Some(list[on].1),
                k @ (VK_TAB | VK_LEFT | VK_RIGHT) => {
                    let back = k == VK_RIGHT || k == VK_TAB && unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                    on = (on + if back { list.len() - 1 } else { 1 }) % list.len();
                    pane.dirty = true;
                }
                _ => {}
            },
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let was = hit(&pane);
                pane.mouse = if msg.message == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((msg.lParam.0 as i16) as f32, ((msg.lParam.0 >> 16) as i16) as f32) };
                track_leave(pane.hwnd);
                let now = hit(&pane);
                pane.dirty |= was != now || msg.message == WM_LBUTTONDOWN || msg.message == WM_LBUTTONUP;
                match msg.message {
                    WM_LBUTTONDOWN => down = now,
                    WM_LBUTTONUP if now.is_some() && now == down => answer = now.map(|i| list[i].1),
                    _ => {}
                }
            }
            _ => _ = unsafe { DispatchMessageW(&msg) },
        }
    }
    unsafe {
        // Antes de irse: si no, Windows le daría el foco a otra app.
        if let Some(o) = owner {
            let _ = EnableWindow(o, true);
        }
        if GetForegroundWindow() == pane.hwnd {
            let _ = SetForegroundWindow(owner.unwrap_or(before));
        }
    }
    Some(answer.unwrap_or(escape))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sentence_is_the_title() {
        assert_eq!(split("No se pudo bajar. Revisa tu conexión."), ("No se pudo bajar.".into(), vec!["Revisa tu conexión.".into()]));
        assert_eq!(split("¿Borrar “a. b”?\n\nVa a la Papelera."), ("¿Borrar “a. b”?".into(), vec!["Va a la Papelera.".into()]));
        assert_eq!(split(&"x".repeat(90)).0.split(' ').count(), 3);
        assert_eq!((buttons(MB_OK | MB_ICONWARNING).1, buttons(MB_OKCANCEL | MB_ICONQUESTION).1, buttons(MB_YESNOCANCEL).0.len()), (IDOK, IDCANCEL, 3));
    }
}
