use super::{BLUE, Canvas, INK, LINE, MINT, MUTED, PAGE, TEAL, WHITE, model_path_chart, rgb};
use crate::{
    model::{Layout, Point, Rect},
    platform::{
        localize::task_label,
        trainer::Trainer,
        win,
        workspace::{BODY_LEFT, Frame, Page, RAIL, TRAINING_STATS_TOP},
    },
};
use mimetism::profiles::{InputDevice, TimingProfile};
use windows_sys::Win32::{
    Graphics::Gdi::{
        DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK,
        DrawFocusRect,
    },
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
        WindowsAndMessaging::*,
    },
};

const RAIL_BG: u32 = rgb(22, 32, 52);
const RAIL_ACTIVE: u32 = rgb(45, 60, 91);
const RAIL_TEXT: u32 = rgb(220, 228, 246);
const ACCENT: u32 = rgb(48, 75, 183);
const ACCENT_DOWN: u32 = rgb(39, 58, 144);
const DISABLED: u32 = rgb(232, 237, 246);
const TRACK: u32 = rgb(229, 237, 248);
const SOFT_BLUE: u32 = rgb(242, 246, 255);
const SOFT_GREEN: u32 = rgb(231, 249, 242);
const SOFT_RED: u32 = rgb(255, 239, 234);
const RED: u32 = rgb(137, 50, 34);

#[derive(Clone, Copy)]
pub enum ButtonStyle {
    Navigation(bool),
    Primary,
    Secondary,
    Filter,
    Rail,
}

pub fn owner_button(item: &DRAWITEMSTRUCT, dpi: u32, style: ButtonStyle) {
    let bounds = win::rect(item.rcItem);
    let c = Canvas {
        dc: item.hDC,
        width: bounds.width(),
        height: bounds.height(),
        dpi: dpi as i32,
    };
    let disabled = item.itemState & ODS_DISABLED != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let (background, mut fill, mut border, mut ink) = match style {
        ButtonStyle::Navigation(true) => (RAIL_BG, RAIL_ACTIVE, None, WHITE),
        ButtonStyle::Navigation(false) => (
            RAIL_BG,
            if pressed { RAIL_ACTIVE } else { RAIL_BG },
            None,
            RAIL_TEXT,
        ),
        ButtonStyle::Rail => (RAIL_BG, RAIL_ACTIVE, None, WHITE),
        ButtonStyle::Primary => (
            PAGE,
            if pressed { ACCENT_DOWN } else { ACCENT },
            None,
            WHITE,
        ),
        ButtonStyle::Secondary => (
            PAGE,
            if pressed { SOFT_BLUE } else { WHITE },
            Some(LINE),
            INK,
        ),
        ButtonStyle::Filter => (
            WHITE,
            if pressed { SOFT_BLUE } else { PAGE },
            Some(LINE),
            INK,
        ),
    };
    if disabled {
        fill = DISABLED;
        border = None;
        ink = MUTED;
    }
    c.fill(bounds, background);
    c.card(bounds, Some(fill), border);
    let navigation = matches!(style, ButtonStyle::Navigation(_));
    if matches!(style, ButtonStyle::Navigation(true)) {
        c.fill(
            Rect {
                left: bounds.left + c.dip(3),
                top: bounds.top + c.dip(12),
                right: bounds.left + c.dip(6),
                bottom: bounds.bottom - c.dip(12),
            },
            MINT,
        );
    }
    let text = Rect {
        left: bounds.left + c.dip(if navigation { 15 } else { 3 }),
        right: bounds.right - c.dip(3),
        ..bounds
    };
    let align = if navigation { DT_LEFT } else { DT_CENTER };
    c.text(
        &win::text(item.hwndItem),
        text,
        if matches!(style, ButtonStyle::Filter) {
            14
        } else {
            15
        },
        600,
        ink,
        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align,
    );
    if item.itemState & ODS_FOCUS != 0 {
        let inset = c.dip(3);
        let focus = Rect {
            left: bounds.left + inset,
            top: bounds.top + inset,
            right: bounds.right - inset,
            bottom: bounds.bottom - inset,
        };
        unsafe {
            DrawFocusRect(item.hDC, &super::native(focus));
        }
    }
}

pub fn list_row(item: &DRAWITEMSTRUCT, dpi: u32) {
    let bounds = win::rect(item.rcItem);
    let c = Canvas {
        dc: item.hDC,
        width: bounds.width(),
        height: bounds.height(),
        dpi: dpi as i32,
    };
    c.fill(bounds, WHITE);
    if item.itemID == u32::MAX {
        return;
    }
    let index = item.itemID as usize;
    let characters = win::send(item.hwndItem, LB_GETTEXTLEN, index, 0);
    if characters <= 0 {
        return;
    }
    let mut buffer = vec![0u16; characters as usize + 1];
    win::send(
        item.hwndItem,
        LB_GETTEXT,
        index,
        buffer.as_mut_ptr() as isize,
    );
    let checked = item.itemState & ODS_SELECTED != 0;
    let disabled = item.itemState & ODS_DISABLED != 0;
    let fill = if checked { SOFT_BLUE } else { WHITE };
    let row = Rect {
        bottom: bounds.bottom - c.dip(1),
        ..bounds
    };
    c.card(row, Some(fill), None);
    let center = Point {
        x: bounds.left + c.dip(13),
        y: bounds.center().y,
    };
    let mark = Rect::centered(center, c.dip(15), c.dip(15));
    c.shape(
        mark,
        Some(if checked { ACCENT } else { WHITE }),
        (!checked).then_some(LINE),
        c.dip(4),
        false,
    );
    if checked {
        c.line(
            Point {
                x: center.x - c.dip(4),
                y: center.y,
            },
            Point {
                x: center.x - c.dip(1),
                y: center.y + c.dip(3),
            },
            WHITE,
            1,
        );
        c.line(
            Point {
                x: center.x - c.dip(1),
                y: center.y + c.dip(3),
            },
            Point {
                x: center.x + c.dip(5),
                y: center.y - c.dip(4),
            },
            WHITE,
            1,
        );
    }
    c.text(
        &win::from_wide(&buffer),
        Rect {
            left: bounds.left + c.dip(29),
            right: bounds.right - c.dip(5),
            ..bounds
        },
        15,
        500,
        if disabled { MUTED } else { INK },
        DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    if item.itemState & ODS_FOCUS != 0 {
        unsafe {
            DrawFocusRect(item.hDC, &item.rcItem);
        }
    }
}

pub fn shell(c: &Canvas, frame: Frame, page: Page, display_status: &str, busy: bool) {
    c.backdrop(PAGE);
    let a = |l, t, r, b| frame.area(l, t, r, b);
    let rail = a(0, 0, RAIL, 656);
    c.card(rail, Some(RAIL_BG), None);
    let mark = a(19, 27, 58, 66);
    c.card(mark, Some(MINT), None);
    let here = a(28, 36, 49, 57);
    c.shape(here, None, Some(RAIL_BG), 0, true);
    c.shape(a(35, 43, 42, 50), Some(RAIL_BG), None, 0, true);
    c.text(
        "Mimetism",
        a(68, 27, RAIL - 8, 66),
        20,
        650,
        WHITE,
        DT_SINGLELINE | DT_VCENTER,
    );
    c.fill(a(20, 92, RAIL - 20, 93), RAIL_ACTIVE);
    c.text(
        tr!("Language", "Idioma"),
        a(15, 439, RAIL - 14, 463),
        14,
        600,
        WHITE,
        DT_SINGLELINE | DT_VCENTER,
    );
    if busy {
        c.text(
            tr!("Training in progress", "Treino em andamento"),
            a(19, 544, RAIL - 13, 569),
            14,
            600,
            MINT,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    let field = frame.right - 373;
    c.text(
        page.label(),
        a(BODY_LEFT, 21, field - 13, 63),
        32,
        650,
        INK,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    c.text(
        display_status,
        a(BODY_LEFT, 69, field - 12, 98),
        14,
        500,
        MUTED,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    c.text(
        tr!("Collection", "Coleção"),
        a(field + 1, 28, frame.right - 163, 51),
        14,
        600,
        INK,
        DT_SINGLELINE,
    );
    c.fill(a(BODY_LEFT, 102, frame.right, 103), LINE);
}

pub struct Dashboard<'a> {
    pub level: &'a str,
    pub setup: &'a str,
    pub exercise_count: usize,
    pub current: usize,
    pub goal: usize,
    pub progress: &'a str,
    pub details: &'a str,
    pub complete: bool,
}

pub fn collection(c: &Canvas, frame: Frame, d: Dashboard<'_>) {
    let a = |l, t, r, b| frame.area(l, t, r, b);
    let split = frame.split;
    let right = frame.right;
    c.card(a(BODY_LEFT, 119, split, 446), Some(WHITE), Some(LINE));
    c.card(a(split + 13, 119, right, 446), Some(WHITE), Some(LINE));
    c.text(
        tr!("Exercises", "Exercícios"),
        a(BODY_LEFT + 16, 130, split - 12, 160),
        20,
        650,
        INK,
        DT_SINGLELINE,
    );
    c.text(
        &trf!("{} selected", "{} selecionados", d.exercise_count),
        a(split - 121, 132, split - 17, 158),
        14,
        600,
        MUTED,
        DT_SINGLELINE | DT_RIGHT | DT_VCENTER,
    );
    c.text(
        tr!("Training setup", "Configuração de treino"),
        a(split + 30, 129, right - 13, 156),
        17,
        650,
        INK,
        DT_SINGLELINE,
    );
    c.text(
        tr!("Displays in this setup", "Telas nesta configuração"),
        a(split + 30, 218, right - 15, 245),
        17,
        650,
        INK,
        DT_SINGLELINE,
    );
    c.text(
        d.setup,
        a(split + 30, 376, right - 16, 432),
        14,
        400,
        MUTED,
        DT_WORDBREAK | DT_END_ELLIPSIS,
    );

    c.card(a(BODY_LEFT, 459, right, 569), Some(WHITE), Some(LINE));
    let label_x = BODY_LEFT + 16;
    c.text(
        d.progress,
        a(label_x, 470, right - 180, 497),
        18,
        650,
        if d.complete { TEAL } else { INK },
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    c.text(
        d.level,
        a(right - 187, 472, right - 16, 496),
        14,
        600,
        MUTED,
        DT_SINGLELINE | DT_RIGHT | DT_END_ELLIPSIS,
    );
    let bar = a(label_x, 504, right - 16, 512);
    c.card(bar, Some(TRACK), None);
    if let Some(width) = (bar.width() as usize * d.current.min(d.goal)).checked_div(d.goal)
        && width > 0
    {
        c.card(
            Rect {
                right: bar.left + width as i32,
                ..bar
            },
            Some(if d.complete { TEAL } else { ACCENT }),
            None,
        );
    }
    c.text(
        d.details,
        a(label_x, 526, right - 16, 559),
        14,
        400,
        MUTED,
        DT_WORDBREAK | DT_END_ELLIPSIS,
    );
}

fn stats(c: &Canvas, frame: Frame, top: i32, values: [(&str, String); 3]) {
    let width = (frame.right - BODY_LEFT - 24) / 3;
    for (i, (label, value)) in values.into_iter().enumerate() {
        let left = BODY_LEFT + i as i32 * (width + 12);
        let right = if i == 2 { frame.right } else { left + width };
        c.card(
            frame.area(left, top, right, top + 87),
            Some(WHITE),
            Some(LINE),
        );
        c.text(
            &value,
            frame.area(left + 16, top + 10, right - 10, top + 50),
            28,
            650,
            ACCENT,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        c.text(
            label,
            frame.area(left + 16, top + 56, right - 10, top + 78),
            14,
            500,
            MUTED,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }
}

fn profile_label(c: &Canvas, frame: Frame) {
    c.text(
        tr!("Profile", "Perfil"),
        frame.area(BODY_LEFT, 113, BODY_LEFT + 69, 142),
        13,
        600,
        MUTED,
        DT_SINGLELINE | DT_VCENTER,
    );
}

pub fn training(c: &Canvas, frame: Frame, trainer: Option<&Trainer>, device: InputDevice) {
    profile_label(c, frame);
    let a = |l, t, r, b| frame.area(l, t, r, b);
    if device != InputDevice::Mouse {
        timing_training(c, frame, trainer, device);
        return;
    }
    let Some(trainer) = trainer else {
        empty_model(
            c,
            frame,
            tr!(
                "Select a saved collection, or create a new one in Collect data.",
                "Selecione uma coleção salva ou crie uma em Coletar dados."
            ),
        );
        return;
    };
    let profile = trainer.profile.as_ref();
    stats(
        c,
        frame,
        TRAINING_STATS_TOP,
        [
            (
                tr!("Recorded mouse rounds", "Rodadas de mouse"),
                trainer.audit.rounds.to_string(),
            ),
            (
                tr!("Fitted samples", "Amostras usadas"),
                profile.map_or_else(|| "—".into(), |p| p.audit.fit_samples.to_string()),
            ),
            (
                tr!("Capture sessions", "Sessões de coleta"),
                trainer.audit.sessions.to_string(),
            ),
        ],
    );

    let split = frame.split;
    c.card(a(BODY_LEFT, 259, split, 484), Some(WHITE), Some(LINE));
    c.card(
        a(split + 13, 259, frame.right, 484),
        Some(WHITE),
        Some(LINE),
    );
    c.text(
        tr!("Mouse path", "Trajetória do mouse"),
        a(BODY_LEFT + 16, 271, split - 10, 303),
        20,
        650,
        INK,
        DT_SINGLELINE,
    );
    c.text(
        tr!("Holdout timing", "Tempos de validação"),
        a(split + 30, 271, frame.right - 12, 303),
        20,
        650,
        INK,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    if let Some(profile) = profile {
        let (recorded, fitted) = profile.plot();
        model_path_chart(
            c,
            a(BODY_LEFT + 24, 323, split - 25, 418),
            &recorded,
            &fitted,
        );
        let middle = BODY_LEFT + (split - BODY_LEFT) / 2;
        if !recorded.is_empty() {
            c.text(
                tr!("Held-out trace", "Trajetória de teste"),
                a(BODY_LEFT + 17, 448, middle + 6, 475),
                14,
                650,
                BLUE,
                DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        c.text(
            tr!("Fitted path", "Trajetória do modelo"),
            a(middle + 12, 448, split - 14, 475),
            14,
            650,
            TEAL,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if let Some(heldout) = &profile.holdout {
            c.text(
                &trf!(
                    "{} fit rounds · {} held out",
                    "{} rodadas de treino · {} de teste",
                    heldout.train_trials,
                    heldout.test_trials
                ),
                a(split + 30, 305, frame.right - 14, 331),
                14,
                400,
                MUTED,
                DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let metric = |label: &str, value: Option<f64>| {
                value.map_or_else(
                    || format!("{label} · —"),
                    |ms| format!("{label} · {ms:.0} ms"),
                )
            };
            for (i, text) in [
                metric(
                    tr!("Cue to click", "Do sinal ao clique"),
                    heldout.cue_to_action_mae_ms,
                ),
                metric(tr!("Movement", "Movimento"), heldout.movement_mae_ms),
                metric(
                    tr!("Button hold", "Duração do clique"),
                    heldout.button_hold_mae_ms,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 333 + i as i32 * 29;
                c.text(
                    &text,
                    a(split + 30, y, frame.right - 14, y + 27),
                    16,
                    650,
                    INK,
                    DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
            c.text(
                &trf!(
                    "Mean absolute error · {} scored",
                    "Erro médio absoluto · {} avaliadas",
                    heldout.scored_approaches
                ),
                a(split + 30, 424, frame.right - 14, 472),
                14,
                400,
                MUTED,
                DT_WORDBREAK,
            );
        } else {
            c.text(
                tr!(
                    "A second capture session enables held-out timing evaluation.",
                    "Uma segunda sessão de coleta permite avaliar os tempos em rodadas separadas."
                ),
                a(split + 30, 315, frame.right - 16, 444),
                15,
                400,
                MUTED,
                DT_WORDBREAK,
            );
        }
    } else {
        c.text(
            tr!(
                "Train to see the fitted path.",
                "Treine para ver a trajetória do modelo."
            ),
            a(BODY_LEFT + 18, 315, split - 18, 436),
            15,
            400,
            MUTED,
            DT_WORDBREAK,
        );
        c.text(
            tr!(
                "Add a second capture session to evaluate timings on held-out rounds.",
                "Faça uma segunda sessão de coleta para avaliar os tempos em rodadas separadas."
            ),
            a(split + 30, 315, frame.right - 18, 436),
            15,
            400,
            MUTED,
            DT_WORDBREAK,
        );
    }
    let audit = profile.map_or(&trainer.audit, |p| &p.audit);
    let status = trf!(
        "CPU statistical fit  ·  {} misses  ·  {} excluded  ·  {} display {}",
        "Ajuste estatístico na CPU · {} falhas · {} excluídas · {} {} de tela",
        audit.misses,
        audit.excluded,
        audit.layouts,
        if audit.layouts == 1 {
            tr!("layout", "configuração")
        } else {
            tr!("layouts", "configurações")
        }
    );
    c.text(
        &status,
        a(BODY_LEFT, 493, frame.right, 516),
        14,
        500,
        MUTED,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    let new_rounds = trainer.audit.rounds.saturating_sub(audit.rounds);
    let note = if !trainer.note.is_empty() {
        trainer.note.clone()
    } else if new_rounds > 0 {
        trf!(
            "{new_rounds} new rounds are ready to add to the fit.",
            "Há {new_rounds} novas rodadas para adicionar ao perfil."
        )
    } else if trainer.audit.recognized < 3 {
        tr!(
            "Collect three successful mouse rounds to start fitting.",
            "Conclua três rodadas de mouse com sucesso para treinar."
        )
        .into()
    } else {
        String::new()
    };
    c.text(
        &note,
        a(
            BODY_LEFT,
            516,
            frame.right,
            if frame.compact_profile_actions() {
                549
            } else {
                576
            },
        ),
        15,
        600,
        TEAL,
        DT_WORDBREAK | DT_END_ELLIPSIS,
    );
}

fn timing_training(c: &Canvas, frame: Frame, trainer: Option<&Trainer>, device: InputDevice) {
    let Some(trainer) = trainer else {
        empty_model(
            c,
            frame,
            tr!(
                "Select a saved collection, or create a new one in Collect data.",
                "Selecione uma coleção salva ou crie uma em Coletar dados."
            ),
        );
        return;
    };
    let a = |l, t, r, b| frame.area(l, t, r, b);
    let profile = trainer.timing(device);
    let recognized = trainer.recognized(device);
    stats(
        c,
        frame,
        TRAINING_STATS_TOP,
        [
            (
                tr!("Recognized rounds", "Rodadas bem-sucedidas"),
                recognized.to_string(),
            ),
            (
                tr!("Fitted rounds", "Rodadas usadas"),
                profile.map_or_else(|| "—".into(), |p| p.trial_ids.len().to_string()),
            ),
            (
                tr!("Capture sessions", "Sessões de coleta"),
                trainer.sessions(device).to_string(),
            ),
        ],
    );
    if let Some(profile) = profile.filter(|_| device == InputDevice::Keyboard) {
        keyboard_timing(c, frame, profile);
    } else {
        c.card(a(BODY_LEFT, 259, frame.right, 486), Some(WHITE), Some(LINE));
        c.text(
            if device == InputDevice::Keyboard {
                tr!("Typing timing", "Tempos de digitação")
            } else {
                tr!("Touch timing", "Tempos de toque")
            },
            a(BODY_LEFT + 18, 272, frame.right - 14, 304),
            20,
            650,
            INK,
            DT_SINGLELINE,
        );
        if let Some(profile) = profile {
            let metrics = [
                (
                    tr!("Cue to first contact", "Do sinal ao primeiro toque"),
                    profile.reaction,
                ),
                (tr!("Tap contact", "Duração do toque"), profile.hold),
                (tr!("Between taps", "Entre toques"), profile.gap),
                (
                    tr!(
                        "Contact frame interval",
                        "Intervalo entre amostras de toque"
                    ),
                    profile.frame,
                ),
            ];
            for (index, (name, distribution)) in metrics.into_iter().enumerate() {
                let y = 311 + 37 * index as i32;
                let value = distribution
                    .mean_ms()
                    .map_or_else(|| "—".into(), |ms| format!("{ms:.0} ms"));
                c.text(
                    name,
                    a(BODY_LEFT + 20, y, frame.right - 112, y + 29),
                    16,
                    500,
                    INK,
                    DT_SINGLELINE | DT_VCENTER,
                );
                c.text(
                    &value,
                    a(frame.right - 107, y, frame.right - 20, y + 29),
                    16,
                    650,
                    ACCENT,
                    DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
                );
                if index < metrics.len() - 1 {
                    c.fill(a(BODY_LEFT + 20, y + 33, frame.right - 20, y + 34), LINE);
                }
            }
        } else {
            c.text(
            tr!("Train fresh from successful rounds, or import a profile for this device.", "Treine um perfil com rodadas bem-sucedidas ou importe um perfil para este dispositivo."),
            a(BODY_LEFT + 20, 317, frame.right - 22, 441),
            15,
            400,
            MUTED,
            DT_WORDBREAK,
        );
        }
    }
    let note = if !trainer.note.is_empty() {
        trainer.note.as_str()
    } else if profile.is_some() {
        tr!(
            "Collect new rounds and choose Fine-tune to add them to this profile.",
            "Faça novas rodadas e escolha Ajustar perfil para adicioná-las."
        )
    } else {
        tr!(
            "Collect three successful rounds to train a fresh profile.",
            "Conclua três rodadas com sucesso para treinar um perfil."
        )
    };
    c.text(
        note,
        a(
            BODY_LEFT,
            513,
            frame.right,
            if frame.compact_profile_actions() {
                549
            } else {
                576
            },
        ),
        15,
        600,
        TEAL,
        DT_WORDBREAK | DT_END_ELLIPSIS,
    );
}

fn keyboard_timing(c: &Canvas, frame: Frame, profile: &TimingProfile) {
    let a = |l, t, r, b| frame.area(l, t, r, b);
    let metrics = [
        (
            tr!("Cue to first key", "Do sinal à primeira tecla"),
            profile.reaction,
        ),
        (tr!("Key hold", "Duração da tecla"), profile.hold),
        (tr!("Between keys", "Entre teclas"), profile.gap),
        (tr!("After a space", "Após um espaço"), profile.word_gap),
    ];
    let scale = metrics
        .iter()
        .filter_map(|(_, timing)| Some(timing.mean_ms()? + timing.stddev_ms()?))
        .fold(1.0_f64, f64::max);
    c.card(a(BODY_LEFT, 259, frame.right, 471), Some(WHITE), Some(LINE));
    c.text(
        tr!("Fitted typing timings", "Tempos de digitação ajustados"),
        a(BODY_LEFT + 17, 272, frame.right - 220, 304),
        19,
        650,
        INK,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    c.text(
        tr!("Mean ± SD · n measurements", "Média ± desvio · n medições"),
        a(frame.right - 213, 273, frame.right - 17, 304),
        13,
        500,
        MUTED,
        DT_SINGLELINE | DT_RIGHT | DT_VCENTER,
    );
    for (index, (name, timing)) in metrics.into_iter().enumerate() {
        let y = 315 + index as i32 * 35;
        let left = BODY_LEFT + 17;
        let right = frame.right - 17;
        c.text(
            name,
            a(left, y, left + 171, y + 32),
            15,
            500,
            INK,
            DT_SINGLELINE | DT_VCENTER,
        );
        let bar = a(left + 173, y + 11, right - 189, y + 21);
        c.card(bar, Some(TRACK), None);
        let label = if let (Some(mean), Some(deviation)) = (timing.mean_ms(), timing.stddev_ms()) {
            let x_at = |ms: f64| {
                bar.left + (f64::from(bar.width()) * (ms / scale).clamp(0.0, 1.0)).round() as i32
            };
            c.card(
                Rect {
                    right: x_at(mean).max(bar.left + 1),
                    ..bar
                },
                Some(ACCENT),
                None,
            );
            let y = bar.center().y;
            let low = x_at(mean - deviation);
            let high = x_at(mean + deviation);
            let cap = frame.px(7);
            c.line(Point { x: low, y }, Point { x: high, y }, TEAL, 2);
            for x in [low, high] {
                c.line(Point { x, y: y - cap }, Point { x, y: y + cap }, TEAL, 2);
            }
            let count = timing.sample_count();
            format!("{mean:.1} ± {deviation:.1} ms · n={count}")
        } else {
            "—".into()
        };
        c.text(
            &label,
            a(right - 183, y, right, y + 32),
            14,
            600,
            INK,
            DT_SINGLELINE | DT_VCENTER | DT_RIGHT | DT_END_ELLIPSIS,
        );
    }
}

fn keyboard_inference(c: &Canvas, frame: Frame, trainer: &Trainer) {
    let Some(profile) = trainer.timing(InputDevice::Keyboard) else {
        empty_model(
            c,
            frame,
            tr!(
                "Train or import a keyboard profile on the Train model tab.",
                "Treine ou importe um perfil de teclado na aba Treinar modelo."
            ),
        );
        return;
    };
    let report = trainer.keyboard_report.as_ref();
    let results = report.filter(|report| !report.rounds.is_empty());
    let outcomes = results.map_or_else(
        || "—".into(),
        |report| {
            let matched = report
                .rounds
                .iter()
                .filter(|round| round.prompt == round.typed)
                .count();
            format!("{matched} / {}", report.rounds.len())
        },
    );
    let events = results.map_or_else(
        || "—".into(),
        |report| {
            report
                .rounds
                .iter()
                .map(|round| round.plan.events.len())
                .sum::<usize>()
                .to_string()
        },
    );
    stats(
        c,
        frame,
        TRAINING_STATS_TOP,
        [
            (
                tr!(
                    "Text matched in last run",
                    "Textos corretos no último teste"
                ),
                outcomes,
            ),
            (
                tr!("Key events replayed", "Eventos de tecla reproduzidos"),
                events,
            ),
            (
                tr!("Fitted rounds", "Rodadas usadas"),
                profile.trial_ids.len().to_string(),
            ),
        ],
    );
    keyboard_timing(c, frame, profile);

    let a = |l, t, r, b| frame.area(l, t, r, b);
    let left = BODY_LEFT + 17;
    let right = frame.right - 17;
    c.card(a(BODY_LEFT, 483, frame.right, 581), Some(WHITE), Some(LINE));
    let active = trainer.keyboard_run.as_ref().and_then(|run| run.current());
    let last = results.and_then(|report| report.rounds.last());
    let (title, sample) = if let Some((index, round)) = active {
        let total = super::super::replay::UI_ROUNDS;
        (
            trf!(
                "Test {index} of {total} · {}",
                "Teste {index} de {total} · {}",
                task_label(round.task)
            ),
            Some(round),
        )
    } else if let Some(round) = last {
        (
            trf!(
                "Last test · {}",
                "Último teste · {}",
                task_label(round.task)
            ),
            Some(round),
        )
    } else {
        (tr!("Typing preview", "Prévia da digitação").into(), None)
    };
    c.text(
        &title,
        a(left, 493, right, 518),
        16,
        650,
        INK,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    if let Some(round) = sample {
        c.text(
            &trf!("Prompt: {}", "Enunciado: {}", round.prompt),
            a(left, 522, right, 546),
            15,
            400,
            MUTED,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        c.text(
            &trf!("Typed: {}", "Digitado: {}", round.typed),
            a(left, 548, right, 574),
            16,
            600,
            TEAL,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    } else {
        c.text(
            tr!(
                "Run five tests to watch the profile type sentences.",
                "Execute cinco testes para ver o perfil digitar frases."
            ),
            a(left, 525, right, 568),
            15,
            400,
            MUTED,
            DT_WORDBREAK,
        );
    }
}

pub fn inference(
    c: &Canvas,
    frame: Frame,
    trainer: Option<&Trainer>,
    layout: &Layout,
    device: InputDevice,
) {
    profile_label(c, frame);
    let a = |l, t, r, b| frame.area(l, t, r, b);
    let Some(trainer) = trainer else {
        empty_model(
            c,
            frame,
            tr!(
                "Select a saved collection to run inference tests.",
                "Selecione uma coleção salva para testar a inferência."
            ),
        );
        return;
    };
    match device {
        InputDevice::Keyboard => return keyboard_inference(c, frame, trainer),
        InputDevice::Touch => {
            return empty_model(
                c,
                frame,
                tr!(
                    "Select a mouse or keyboard profile to run tests.",
                    "Selecione um perfil de mouse ou teclado para executar os testes."
                ),
            );
        }
        InputDevice::Mouse => {}
    }
    let Some(profile) = &trainer.profile else {
        empty_model(
            c,
            frame,
            tr!(
                "Train a mouse model to run inference tests.",
                "Treine um modelo de mouse para testar a inferência."
            ),
        );
        return;
    };
    let report = trainer.validation.as_ref();
    let available = profile.conditions(layout);
    let outcomes = report.map_or_else(
        || "—".into(),
        |report| {
            format!(
                "{} / {}",
                report
                    .results
                    .iter()
                    .filter(|result| result.recognized)
                    .count(),
                report.results.len()
            )
        },
    );
    let actions = report.map_or_else(
        || "—".into(),
        |report| {
            report
                .results
                .iter()
                .map(|result| result.applied_events)
                .sum::<usize>()
                .to_string()
        },
    );
    let known_tasks = available
        .into_iter()
        .map(|condition| condition.task)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    stats(
        c,
        frame,
        TRAINING_STATS_TOP,
        [
            (
                tr!("Last run accepted", "Aceitos no último teste"),
                outcomes,
            ),
            (tr!("Actions replayed", "Ações reproduzidas"), actions),
            (
                tr!("Fitted exercises here", "Exercícios com modelo"),
                known_tasks.to_string(),
            ),
        ],
    );
    c.card(a(BODY_LEFT, 252, frame.right, 544), Some(WHITE), Some(LINE));
    c.text(
        tr!("Last test run", "Última execução de teste"),
        a(BODY_LEFT + 16, 264, frame.right - 15, 297),
        20,
        650,
        INK,
        DT_SINGLELINE,
    );
    if let Some(report) = report {
        let left = BODY_LEFT + 17;
        let width = frame.right - left - 17;
        let columns = [
            left,
            left + width * 51 / 100,
            left + width * 71 / 100,
            left + width * 85 / 100,
            left + width,
        ];
        for (i, name) in [
            tr!("Exercise", "Exercício"),
            tr!("Result", "Resultado"),
            tr!("Actions", "Ações"),
            tr!("Elapsed", "Tempo"),
        ]
        .into_iter()
        .enumerate()
        {
            c.text(
                name,
                a(columns[i], 300, columns[i + 1], 321),
                13,
                650,
                MUTED,
                DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        for (i, result) in report.results.iter().take(7).enumerate() {
            let y = 323 + i as i32 * 30;
            if i.is_multiple_of(2) {
                c.card(
                    a(left - 6, y, frame.right - 13, y + 29),
                    Some(SOFT_BLUE),
                    None,
                );
            }
            c.text(
                task_label(result.plan.condition.task),
                a(columns[0], y, columns[1] - 6, y + 28),
                15,
                550,
                INK,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let (status, fill, ink) = if result.recognized {
                (tr!("Accepted", "Aceito"), SOFT_GREEN, TEAL)
            } else {
                (tr!("Missed", "Falhou"), SOFT_RED, RED)
            };
            let pill = a(
                columns[1] - 4,
                y + 3,
                (columns[1] + 82).min(columns[2] - 3),
                y + 26,
            );
            c.card(pill, Some(fill), None);
            c.text(
                status,
                pill,
                13,
                650,
                ink,
                DT_VCENTER | DT_CENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            c.text(
                &result.applied_events.to_string(),
                a(columns[2], y, columns[3], y + 28),
                14,
                500,
                MUTED,
                DT_VCENTER | DT_SINGLELINE,
            );
            c.text(
                &format!("{:.2} s", result.elapsed_us as f64 / 1_000_000.0),
                a(columns[3], y, columns[4], y + 28),
                14,
                500,
                MUTED,
                DT_VCENTER | DT_SINGLELINE,
            );
        }
    } else {
        c.text(
            tr!(
                "Run five rounds to see the model's paths and outcomes.",
                "Execute cinco rodadas para ver as trajetórias e os resultados do modelo."
            ),
            a(BODY_LEFT + 17, 306, frame.right - 15, 365),
            15,
            400,
            MUTED,
            DT_WORDBREAK,
        );
    }
    let note = if known_tasks == 0 {
        tr!(
            "Use a display layout with a fitted model to run these tests.",
            "Use uma configuração de telas com um modelo treinado para executar esses testes."
        )
    } else {
        &trainer.note
    };
    c.text(
        note,
        a(BODY_LEFT, 551, frame.right, 583),
        14,
        550,
        MUTED,
        DT_WORDBREAK | DT_END_ELLIPSIS,
    );
}

fn empty_model(c: &Canvas, frame: Frame, message: &str) {
    c.card(
        frame.area(BODY_LEFT, TRAINING_STATS_TOP, frame.right, 252),
        Some(WHITE),
        Some(LINE),
    );
    c.text(
        message,
        frame.area(BODY_LEFT + 17, 178, frame.right - 17, 234),
        17,
        500,
        INK,
        DT_WORDBREAK,
    );
}
