mod dashboard;

pub use dashboard::{
    ButtonStyle, Dashboard, collection, inference, list_row, owner_button, shell, training,
};

use super::{
    game::{Button, Motion, Phase, Round},
    win,
};
use crate::model::{Display, MENU_ITEMS, Point, Rect, Status, Task};
use std::{collections::VecDeque, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

const fn rgb(red: u32, green: u32, blue: u32) -> u32 {
    red | green << 8 | blue << 16
}
const INK: u32 = rgb(26, 39, 60);
const MUTED: u32 = rgb(71, 89, 113);
const PAGE: u32 = rgb(240, 245, 251);
const WHITE: u32 = rgb(253, 254, 255);
const LINE: u32 = rgb(218, 228, 240);
const TEAL: u32 = rgb(0, 111, 110);
const NIGHT: u32 = rgb(19, 30, 48);
const PLAY_PANEL: u32 = rgb(29, 45, 68);
const PLAY_LINE: u32 = rgb(66, 93, 119);
const PLAY_TEXT: u32 = rgb(230, 241, 250);
const PLAY_MUTED: u32 = rgb(172, 199, 221);
const MINT: u32 = rgb(119, 226, 200);
const ORANGE: u32 = rgb(255, 191, 134);
const PINK: u32 = rgb(248, 152, 160);
const BLUE: u32 = rgb(37, 94, 168);

pub struct Canvas {
    dc: HDC,
    pub width: i32,
    pub height: i32,
    dpi: i32,
}

pub fn font(dpi: u32, height: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -(height * dpi as i32 / 96).max(11),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.into(),
            OUT_DEFAULT_PRECIS.into(),
            CLIP_DEFAULT_PRECIS.into(),
            CLEARTYPE_QUALITY.into(),
            DEFAULT_PITCH.into(),
            win::wide("Segoe UI").as_ptr(),
        )
    }
}

pub fn draw(window: HWND, dpi: u32, paint: impl FnOnce(&Canvas)) -> bool {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(window, &mut ps);
        if dc.is_null() {
            return false;
        }
        let mut dimensions = RECT::default();
        GetClientRect(window, &mut dimensions);
        let width = dimensions.right.max(1);
        let height = dimensions.bottom.max(1);
        let memory = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        let buffered = !memory.is_null() && !bitmap.is_null();
        let previous = if buffered {
            SelectObject(memory, bitmap)
        } else {
            null_mut()
        };
        let canvas = Canvas {
            dc: if buffered { memory } else { dc },
            width,
            height,
            dpi: dpi as i32,
        };
        paint(&canvas);
        if buffered {
            BitBlt(dc, 0, 0, width, height, memory, 0, 0, SRCCOPY);
            SelectObject(memory, previous);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !memory.is_null() {
            DeleteDC(memory);
        }
        GdiFlush();
        EndPaint(window, &ps) != 0
    }
}

impl Canvas {
    pub fn dip(&self, value: i32) -> i32 {
        (value * self.dpi + 48) / 96
    }

    fn instruction(&self, value: &str, anchor: Rect, color: u32, avoid: &[Rect]) -> Option<Rect> {
        let text = win::wide(value);
        let mut extent = SIZE::default();
        unsafe {
            let font = font(self.dpi as u32, 20, 650);
            let previous = SelectObject(self.dc, font);
            GetTextExtentPoint32W(self.dc, text.as_ptr(), text.len() as i32 - 1, &mut extent);
            SelectObject(self.dc, previous);
            DeleteObject(font);
        }
        let edge = self.dip(10);
        let screen = Rect {
            left: edge,
            top: edge,
            right: self.width - edge,
            bottom: self.height - edge,
        };
        let bounds = instruction_bounds(
            screen,
            anchor,
            extent.cx + self.dip(26),
            self.dip(42),
            self.dip(12),
            avoid,
        )?;
        self.card(bounds, Some(PLAY_PANEL), Some(color));
        self.text(
            value,
            bounds,
            20,
            650,
            PLAY_TEXT,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER,
        );
        Some(bounds)
    }

    pub fn fill(&self, r: Rect, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(color);
            FillRect(self.dc, &native(r), brush);
            DeleteObject(brush);
        }
    }

    fn backdrop(&self, color: u32) {
        self.fill(
            Rect {
                left: 0,
                top: 0,
                right: self.width,
                bottom: self.height,
            },
            color,
        );
    }

    fn shape(&self, r: Rect, fill: Option<u32>, outline: Option<u32>, round: i32, oval: bool) {
        unsafe {
            let brush = fill.map_or_else(
                || GetStockObject(NULL_BRUSH),
                |color| CreateSolidBrush(color),
            );
            let pen = outline.map_or_else(
                || GetStockObject(NULL_PEN),
                |color| CreatePen(PS_SOLID, self.dip(2).max(1), color),
            );
            let old_brush = SelectObject(self.dc, brush);
            let old_pen = SelectObject(self.dc, pen);
            if oval {
                Ellipse(self.dc, r.left, r.top, r.right, r.bottom);
            } else {
                RoundRect(self.dc, r.left, r.top, r.right, r.bottom, round, round);
            }
            SelectObject(self.dc, old_pen);
            SelectObject(self.dc, old_brush);
            if fill.is_some() {
                DeleteObject(brush);
            }
            if outline.is_some() {
                DeleteObject(pen);
            }
        }
    }

    pub fn card(&self, r: Rect, fill: Option<u32>, outline: Option<u32>) {
        self.shape(r, fill, outline, self.dip(16), false);
    }

    pub fn line(&self, a: Point, b: Point, color: u32, width: i32) {
        unsafe {
            let pen = CreatePen(PS_SOLID, self.dip(width).max(1), color);
            let old = SelectObject(self.dc, pen);
            MoveToEx(self.dc, a.x, a.y, null_mut());
            LineTo(self.dc, b.x, b.y);
            SelectObject(self.dc, old);
            DeleteObject(pen);
        }
    }

    pub fn text(&self, value: &str, r: Rect, size: i32, weight: i32, color: u32, flags: u32) {
        unsafe {
            let font = font(self.dpi as u32, size, weight);
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, color);
            SetBkMode(self.dc, TRANSPARENT as i32);
            let mut bounds = native(r);
            let text = win::wide(value);
            DrawTextW(
                self.dc,
                text.as_ptr(),
                text.len() as i32 - 1,
                &mut bounds,
                flags | DT_NOPREFIX,
            );
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }

    fn center(&self, value: &str, r: Rect, size: i32, color: u32) {
        self.text(
            value,
            r,
            size,
            600,
            color,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }

    fn rings(&self, r: Rect, color: u32, active: bool) {
        self.shape(
            r,
            Some(if active { PLAY_PANEL } else { NIGHT }),
            Some(color),
            0,
            true,
        );
        let center = r.center();
        let inner = (r.width().min(r.height()) / 3).max(3);
        self.shape(
            Rect::centered(center, inner, inner),
            if active { Some(color) } else { None },
            Some(color),
            0,
            true,
        );
    }

    fn tile(&self, motion: Motion, size: i32, fill: Option<u32>, line: u32) {
        let a = motion.angle.to_radians();
        let local = size as f64 * motion.scale / 2.0;
        let points = [
            (-local, -local),
            (local, -local),
            (local, local),
            (-local, local),
        ]
        .map(|(x, y)| POINT {
            x: motion.center.x + (x * a.cos() - y * a.sin()).round() as i32,
            y: motion.center.y + (x * a.sin() + y * a.cos()).round() as i32,
        });
        unsafe {
            let pen = CreatePen(PS_SOLID, self.dip(2).max(1), line);
            let brush = fill.map_or_else(
                || GetStockObject(NULL_BRUSH),
                |color| CreateSolidBrush(color),
            );
            let before_pen = SelectObject(self.dc, pen);
            let before_brush = SelectObject(self.dc, brush);
            Polygon(self.dc, points.as_ptr(), points.len() as i32);
            SelectObject(self.dc, before_brush);
            SelectObject(self.dc, before_pen);
            if fill.is_some() {
                DeleteObject(brush);
            }
            DeleteObject(pen);
        }
        let mark = Point {
            x: (points[0].x + points[1].x) / 2,
            y: (points[0].y + points[1].y) / 2,
        };
        self.line(motion.center, mark, line, 2);
    }
}

fn native(r: Rect) -> RECT {
    RECT {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}
fn relative(r: Rect, display: &Display) -> Rect {
    let origin = display.bounds;
    Rect {
        left: r.left - origin.left,
        top: r.top - origin.top,
        right: r.right - origin.left,
        bottom: r.bottom - origin.top,
    }
}
fn relative_point(position: Point, display: &Display) -> Point {
    Point {
        x: position.x - display.bounds.left,
        y: position.y - display.bounds.top,
    }
}

fn instruction_bounds(
    screen: Rect,
    anchor: Rect,
    width: i32,
    height: i32,
    gap: i32,
    avoid: &[Rect],
) -> Option<Rect> {
    if screen.width() < width || screen.height() < height {
        return None;
    }
    let center = anchor.center();
    let x = (center.x - width / 2).clamp(screen.left, screen.right - width);
    let y = (center.y - height / 2).clamp(screen.top, screen.bottom - height);
    [
        (x, anchor.bottom + gap),
        (x, anchor.top - gap - height),
        (anchor.right + gap, y),
        (anchor.left - gap - width, y),
    ]
    .into_iter()
    .map(|(left, top)| Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
    .find(|&bounds| {
        screen.intersect(bounds) == Some(bounds)
            && avoid.iter().all(|other| other.intersect(bounds).is_none())
    })
}

fn model_path_chart(c: &Canvas, chart: Rect, recorded: &[[f64; 2]], fitted: &[[f64; 2]]) {
    let extent =
        recorded
            .iter()
            .chain(fitted)
            .fold([0.0f64, 1.0, 0.10], |[min, max, side], value| {
                [
                    min.min(value[0]),
                    max.max(value[0]),
                    side.max(value[1].abs()),
                ]
            });
    let map = |p: [f64; 2]| Point {
        x: chart.left
            + ((p[0] - extent[0]) / (extent[1] - extent[0]) * f64::from(chart.width())).round()
                as i32,
        y: chart.center().y - (p[1] / extent[2] * f64::from(chart.height() / 2)).round() as i32,
    };
    c.line(
        Point {
            x: chart.left,
            y: chart.center().y,
        },
        Point {
            x: chart.right,
            y: chart.center().y,
        },
        LINE,
        1,
    );
    for (points, color) in [(recorded, BLUE), (fitted, TEAL)] {
        for pair in points.windows(2) {
            c.line(map(pair[0]), map(pair[1]), color, 2);
        }
    }
    c.text(
        "Start",
        Rect {
            top: chart.bottom + c.dip(7),
            bottom: chart.bottom + c.dip(26),
            ..chart
        },
        13,
        400,
        MUTED,
        DT_SINGLELINE,
    );
    c.text(
        "Target",
        Rect {
            top: chart.bottom + c.dip(7),
            bottom: chart.bottom + c.dip(26),
            ..chart
        },
        13,
        400,
        MUTED,
        DT_SINGLELINE | DT_RIGHT,
    );
}

pub fn replay_pointer(
    c: &Canvas,
    display: &Display,
    cursor: Point,
    trail: &VecDeque<Point>,
    pressed: bool,
) {
    for (a, b) in trail.iter().zip(trail.iter().skip(1)) {
        if display.bounds.contains(*a) && display.bounds.contains(*b) {
            c.line(
                relative_point(*a, display),
                relative_point(*b, display),
                rgb(44, 145, 150),
                2,
            );
        }
    }
    if display.bounds.contains(cursor) {
        let dot = Rect::centered(relative_point(cursor, display), c.dip(16), c.dip(16));
        c.shape(
            dot,
            Some(if pressed { ORANGE } else { MINT }),
            Some(NIGHT),
            0,
            true,
        );
    }
}

pub fn pause_rect(display: &Display) -> Rect {
    let bounds = display.bounds;
    Rect {
        left: bounds.right - display.px(112),
        top: bounds.top + display.px(20),
        right: bounds.right - display.px(22),
        bottom: bounds.top + display.px(59),
    }
}

pub fn arena(
    c: &Canvas,
    r: &Round,
    display: &Display,
    index: usize,
    level: &str,
    round_number: usize,
    total: usize,
) {
    let px = |n| c.dip(n);
    let to = index == r.trial.condition.to;
    let from = index == r.trial.condition.from;
    c.backdrop(NIGHT);
    let inset = px(26);
    c.fill(
        Rect {
            left: inset,
            top: px(75),
            right: c.width - inset,
            bottom: px(76),
        },
        PLAY_LINE,
    );
    c.text(
        level,
        Rect {
            left: inset,
            top: px(20),
            right: c.width - px(140),
            bottom: px(45),
        },
        18,
        600,
        MINT,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    let caption = trf!(
        "{}  ·  Round {round_number} of {total}",
        "{}  ·  Rodada {round_number} de {total}",
        super::localize::task_label(r.task())
    );
    c.text(
        &caption,
        Rect {
            left: inset,
            top: px(45),
            right: c.width - px(140),
            bottom: px(67),
        },
        14,
        400,
        PLAY_MUTED,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    let pause = relative(pause_rect(display), display);
    c.card(pause, Some(PLAY_PANEL), Some(PLAY_LINE));
    c.center(tr!("Pause", "Pausar"), pause, 14, PLAY_TEXT);

    let task = r.task();
    let advice = if !to && !from {
        tr!("Continue on the active display.", "Continue na tela ativa.").into()
    } else if task.mouse() && !matches!(r.phase, Phase::Lead(_)) {
        String::new()
    } else {
        r.instructions()
    };
    c.text(
        &advice,
        Rect {
            left: inset,
            top: px(90),
            right: c.width - inset,
            bottom: px(155),
        },
        19,
        550,
        PLAY_TEXT,
        DT_WORDBREAK | DT_CENTER,
    );

    if r.awaiting_home() && from {
        let home = relative(r.home(display), display);
        c.rings(home, MINT, false);
        c.instruction(
            tr!("Rest your cursor here", "Deixe o cursor aqui"),
            home,
            MINT,
            &[pause],
        );
        return;
    }
    if r.phase == Phase::Complete || matches!(r.phase, Phase::Observe(_)) {
        if let Some(result) = r.result_rect
            && to
        {
            let result = relative(result, display);
            c.card(result, Some(PLAY_PANEL), Some(MINT));
            c.center(
                super::localize::read_result(&r.trial.prompt),
                result,
                15,
                PLAY_TEXT,
            );
            let instruction = if r.parking_prompted() {
                tr!(
                    "Move the cursor clear of the text",
                    "Mova o cursor para fora do texto"
                )
            } else {
                tr!("Read this result", "Leia o resultado")
            };
            c.instruction(instruction, result, MINT, &[pause]);
        } else if to && let Some((status, _)) = &r.outcome {
            let result = if *status == Status::Recognized {
                tr!("Captured", "Registrado")
            } else {
                tr!("Round recorded", "Rodada registrada")
            };
            let region = Rect::centered(
                Point {
                    x: c.width / 2,
                    y: c.height / 2,
                },
                px(220),
                px(60),
            );
            c.card(region, Some(PLAY_PANEL), Some(PLAY_LINE));
            c.center(
                result,
                region,
                19,
                if *status == Status::Recognized {
                    MINT
                } else {
                    PLAY_MUTED
                },
            );
        }
        return;
    }
    if !r.play_visible() {
        return;
    }
    let target = relative(r.trial.target, display);
    let mut drag_obstacles = [pause, Rect::default(), Rect::default()];
    if task == Task::Drag && from && !r.held {
        let tile = relative(r.home(display), display);
        c.card(tile, Some(PLAY_PANEL), Some(MINT));
        let avoid = if to {
            &[pause, target][..]
        } else {
            &[pause][..]
        };
        if let Some(label) = c.instruction(
            tr!("Drag this tile", "Arraste esta peça"),
            tile,
            MINT,
            avoid,
        ) {
            drag_obstacles[1] = label;
        }
        drag_obstacles[2] = tile;
    }
    if task == Task::Drag && r.held && display.bounds.contains(r.cursor) {
        c.card(
            Rect::centered(relative_point(r.cursor, display), px(46), px(46)),
            Some(PLAY_PANEL),
            Some(MINT),
        );
    }
    if !to {
        return;
    }
    let end = relative_point(r.trial.requested_end, display);
    if task.typing()
        || matches!(
            task,
            Task::Dropdown | Task::ScrollVertical | Task::ScrollHorizontal
        )
    {
        panel(c, r, display);
        let instruction = match task {
            Task::ScrollVertical => Some(tr!(
                "Scroll with the vertical wheel",
                "Use a rolagem vertical"
            )),
            Task::ScrollHorizontal => Some(tr!(
                "Tilt the wheel to scroll sideways",
                "Incline a roda para rolar na horizontal"
            )),
            _ => None,
        };
        if let Some(instruction) = instruction {
            c.instruction(
                instruction,
                relative(r.panel(display), display),
                MINT,
                &[pause],
            );
        }
    } else if task.two_finger()
        || matches!(
            task,
            Task::TouchDrag
                | Task::Pan
                | Task::Swipe
                | Task::MultiTap
                | Task::MultiSwipe
                | Task::EdgeSwipe
        )
    {
        let current = Motion {
            center: relative_point(r.transform.center, display),
            ..r.transform
        };
        if matches!(
            task,
            Task::TouchDrag
                | Task::Pan
                | Task::TwoFingerPan
                | Task::Transform
                | Task::Pinch
                | Task::Spread
                | Task::RotateLeft
                | Task::RotateRight
        ) {
            let center = if matches!(
                task,
                Task::Pinch | Task::Spread | Task::RotateLeft | Task::RotateRight
            ) {
                target.center()
            } else {
                end
            };
            c.tile(
                Motion {
                    center,
                    scale: r.trial.requested_scale,
                    angle: r.trial.requested_rotation,
                },
                target.width(),
                None,
                ORANGE,
            );
        }
        if matches!(task, Task::Swipe | Task::MultiSwipe | Task::EdgeSwipe) {
            let begin = target.center();
            let dx = if end.x > begin.x { 1 } else { -1 };
            c.line(begin, end, ORANGE, 3);
            c.line(
                end,
                Point {
                    x: end.x - dx * px(14),
                    y: end.y - px(12),
                },
                ORANGE,
                3,
            );
            c.line(
                end,
                Point {
                    x: end.x - dx * px(14),
                    y: end.y + px(12),
                },
                ORANGE,
                3,
            );
        }
        c.tile(current, target.width(), Some(PLAY_PANEL), MINT);
    } else if task == Task::Drag {
        c.card(target, None, Some(ORANGE));
        c.instruction(
            tr!("Drop here", "Solte aqui"),
            target,
            ORANGE,
            &drag_obstacles,
        );
    } else {
        let color = if r.release_ready {
            MINT
        } else if r.held {
            ORANGE
        } else {
            PINK
        };
        c.rings(target, color, true);
        let instruction = match (task, r.button(), r.release_ready) {
            (Task::Double, _, _) => Some(tr!("Double-click", "Clique duas vezes")),
            (Task::Hold, _, true) => Some(tr!("Release now", "Solte agora")),
            (Task::Hold, Button::Left, false) => Some(tr!(
                "Hold the left button",
                "Mantenha o botão esquerdo pressionado"
            )),
            (Task::Hold, Button::Right, false) => Some(tr!(
                "Hold the right button",
                "Mantenha o botão direito pressionado"
            )),
            (Task::Hold, Button::Middle, false) => Some(tr!(
                "Hold the middle button",
                "Mantenha o botão do meio pressionado"
            )),
            (Task::Point | Task::Read, Button::Left, _) => {
                Some(tr!("Left-click", "Clique com o botão esquerdo"))
            }
            (Task::Point | Task::Read, Button::Right, _) => {
                Some(tr!("Right-click", "Clique com o botão direito"))
            }
            (Task::Point | Task::Read, Button::Middle, _) => {
                Some(tr!("Middle-click", "Clique com o botão do meio"))
            }
            _ => None,
        };
        if let Some(instruction) = instruction {
            c.instruction(instruction, target, color, &[pause]);
        }
    }
}

fn panel(c: &Canvas, r: &Round, display: &Display) {
    let area = relative(r.panel(display), display);
    let px = |n| c.dip(n);
    c.card(area, Some(PLAY_PANEL), Some(PLAY_LINE));
    let heading = if r.task().typing() {
        r.trial.prompt.clone()
    } else {
        trf!(
            "Find {}",
            "Encontre {}",
            super::localize::fruit(&r.trial.prompt)
        )
    };
    c.text(
        &heading,
        Rect {
            left: area.left + px(14),
            top: area.top + px(14),
            right: area.right - px(14),
            bottom: area.top + px(if r.task().typing() { 114 } else { 55 }),
        },
        21,
        600,
        PLAY_TEXT,
        DT_WORDBREAK,
    );
    if r.task().typing() {
        if r.task() == Task::Edit {
            c.text(
                tr!(
                    "Use the arrow keys to edit. Press Enter to submit.",
                    "Use as setas para editar. Pressione Enter para enviar."
                ),
                Rect {
                    left: area.left + px(14),
                    top: area.top + px(224),
                    right: area.right - px(14),
                    bottom: area.bottom - px(10),
                },
                16,
                500,
                PLAY_MUTED,
                DT_WORDBREAK,
            );
        }
        return;
    }
    if r.task() == Task::Dropdown && !r.menu_open {
        let field = Rect {
            left: area.left + px(13),
            top: area.top + px(57),
            right: area.right - px(13),
            bottom: area.top + px(107),
        };
        c.card(field, Some(NIGHT), Some(PLAY_LINE));
        c.center(
            tr!("Choose a fruit   ▾", "Escolha uma fruta   ▾"),
            field,
            17,
            PLAY_TEXT,
        );
        return;
    }
    let horizontal = r.task() == Task::ScrollHorizontal;
    let viewport = relative(r.list_bounds(display, horizontal), display);
    c.card(viewport, Some(NIGHT), None);
    let side = r.row_size(display, horizontal);
    let offset = if r.task() == Task::Dropdown {
        r.menu_first as i32 * side
    } else {
        r.scroll_px as i32
    };
    unsafe {
        let level = SaveDC(c.dc);
        IntersectClipRect(
            c.dc,
            viewport.left,
            viewport.top,
            viewport.right,
            viewport.bottom,
        );
        for (index, label) in MENU_ITEMS.iter().enumerate() {
            let start = index as i32 * side - offset;
            let row = if horizontal {
                Rect {
                    left: viewport.left + start,
                    right: viewport.left + start + side - px(3),
                    ..viewport
                }
            } else {
                Rect {
                    top: viewport.top + start,
                    bottom: viewport.top + start + side - px(3),
                    ..viewport
                }
            };
            if viewport.intersect(row).is_none() {
                continue;
            }
            let highlighted = r.task() == Task::Dropdown && index == r.menu_highlight;
            c.card(
                row,
                Some(if highlighted { MINT } else { PLAY_PANEL }),
                Some(PLAY_LINE),
            );
            c.center(
                super::localize::fruit(label),
                row,
                16,
                if highlighted { NIGHT } else { PLAY_TEXT },
            );
        }
        if level != 0 {
            RestoreDC(c.dc, level);
        } else {
            SelectClipRgn(c.dc, null_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_labels_fit_near_every_screen_edge_at_mixed_scales() {
        for dpi in [96, 120, 144, 192] {
            let dip = |n: i32| n * dpi / 96;
            let screen = Rect {
                left: 10,
                top: 10,
                right: 1910,
                bottom: 1070,
            };
            for x in [20, 959, 1899] {
                for y in [20, 539, 1059] {
                    let target = Rect::centered(Point { x, y }, 32, 32);
                    let label = instruction_bounds(screen, target, dip(180), dip(42), dip(12), &[])
                        .unwrap();
                    assert_eq!(screen.intersect(label), Some(label));
                    assert!(target.intersect(label).is_none());
                    assert!(
                        label.top == target.bottom + dip(12)
                            || label.bottom == target.top - dip(12)
                            || label.left == target.right + dip(12)
                            || label.right == target.left - dip(12)
                    );
                }
            }
        }
    }

    #[test]
    fn drop_prompt_avoids_another_target_prompt_and_pause() {
        let screen = Rect {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 700,
        };
        let drop = Rect::centered(Point { x: 850, y: 120 }, 40, 40);
        let pause = Rect {
            left: 785,
            top: 45,
            right: 925,
            bottom: 90,
        };
        let source_label = Rect {
            left: 770,
            top: 151,
            right: 934,
            bottom: 195,
        };
        let label = instruction_bounds(screen, drop, 150, 38, 12, &[pause, source_label]).unwrap();
        assert!(pause.intersect(label).is_none());
        assert!(source_label.intersect(label).is_none());
        assert!(drop.intersect(label).is_none());
    }
}
