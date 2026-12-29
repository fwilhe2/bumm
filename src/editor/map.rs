//! The map in the editor: drawn from above, and what the mouse does on it.

use bevy_egui::egui::{self, Align2, Color32, FontId, Key, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, vec2};

use super::{Drag, Editor, Tool};
use crate::{
    check::{raises, watches},
    draft,
    items::Item,
    mission::EXIT,
    plan::{Guard, Plan, Square, Thing},
    props::Kind,
};

fn paint([r, g, b]: [f32; 3]) -> Color32 {
    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgb(c(r), c(g), c(b))
}

/// The color of the square under a thing.
pub fn floor(thing: Thing, roofed: bool) -> Color32 {
    match thing {
        Thing::Wall => Color32::from_rgb(150, 146, 138),
        Thing::Window => Color32::from_rgb(105, 170, 205),
        Thing::Door(..) => Color32::from_rgb(96, 92, 86),
        Thing::Raised | Thing::Lookout | Thing::Stairs(..) => Color32::from_rgb(112, 92, 62),
        Thing::Roofed | Thing::Lamp => Color32::from_rgb(66, 64, 78),
        _ if roofed => Color32::from_rgb(66, 64, 78),
        _ => Color32::from_rgb(50, 60, 48),
    }
}

const RED: Color32 = Color32::from_rgb(235, 75, 60);
const GREEN: Color32 = Color32::from_rgb(90, 215, 110);
const YELLOW: Color32 = Color32::from_rgb(255, 215, 90);

/// What stands on a square, as large as that.
pub fn symbol(p: &egui::Painter, r: Rect, thing: Thing) {
    let (c, s) = (r.center(), r.width());
    let line = |w: f32, color: Color32| Stroke::new((s * w).max(1.0), color);
    let letter = |text: &str, color: Color32| {
        if s > 9.0 {
            p.text(c, Align2::CENTER_CENTER, text, FontId::proportional(s * 0.7), color);
        }
    };
    let packed = |color: Color32, text: &str| {
        p.rect_filled(r.shrink(s * 0.2), s * 0.1, color);
        letter(text, Color32::BLACK);
    };
    // An arrowhead from the middle that way.
    let arrow = |way: (i32, i32), color: Color32| {
        let (d, a) = (vec2(way.0 as f32, way.1 as f32) * s, vec2(-way.1 as f32, way.0 as f32) * s);
        p.add(Shape::convex_polygon(vec![c + d * 0.5, c + a * 0.3 + d * 0.12, c - a * 0.3 + d * 0.12], color, Stroke::NONE));
    };
    match thing {
        Thing::Wall | Thing::Window | Thing::Open | Thing::Roofed | Thing::Raised => {}
        Thing::Stairs(x, z) => {
            for i in 0..4 {
                let along = (i as f32 / 4.0 - 0.4) * s;
                let (d, a) = (vec2(x as f32, z as f32) * along, vec2(-z as f32, x as f32) * s * 0.42);
                p.line_segment([c + d - a, c + d + a], line(0.05, Color32::from_rgb(200, 170, 120)));
            }
            arrow((x, z), Color32::WHITE);
        }
        Thing::Cover => drop(p.rect_filled(r.shrink(s * 0.14), s * 0.06, Color32::from_rgb(190, 188, 180))),
        Thing::Crates => {
            let b = r.shrink(s * 0.08);
            p.rect_filled(b, 0.0, Color32::from_rgb(150, 105, 60));
            p.line_segment([b.min, b.max], line(0.07, Color32::from_rgb(90, 60, 30)));
            p.line_segment([b.right_top(), b.left_bottom()], line(0.07, Color32::from_rgb(90, 60, 30)));
        }
        Thing::Prop(kind) => {
            let brown = Color32::from_rgb(150, 105, 60);
            match kind {
                Kind::Crate | Kind::Pallet | Kind::Table | Kind::Plank | Kind::Block | Kind::Cinder => drop(p.rect_filled(r.shrink(s * 0.24), 0.0, brown)),
                Kind::Fuel => drop(p.circle(c, s * 0.24, Color32::from_rgb(225, 105, 30), line(0.1, Color32::BLACK))),
                Kind::Gas => drop(p.circle_filled(c, s * 0.2, Color32::from_rgb(240, 140, 40))),
                Kind::Tyre => drop(p.circle_stroke(c, s * 0.22, line(0.14, Color32::from_rgb(20, 20, 20)))),
                _ => drop(p.circle_filled(c, s * 0.24, Color32::from_rgb(90, 125, 140))),
            }
        }
        Thing::Lamp => drop(p.circle_filled(c, s * 0.16, Color32::from_rgb(255, 235, 160))),
        Thing::Lantern => {
            p.circle_filled(c, s * 0.16, Color32::from_rgb(255, 235, 160));
            p.circle_stroke(c, s * 0.32, line(0.06, Color32::from_rgb(200, 180, 110)));
        }
        Thing::Door(needs, color) => {
            p.rect_filled(r.shrink(s * 0.12), 0.0, paint(color));
            if needs.is_some() {
                p.circle_filled(c, s * 0.16, Color32::BLACK);
                p.circle_filled(c, s * 0.08, YELLOW);
            }
        }
        Thing::Start => {
            p.circle_filled(c, s * 0.45, GREEN);
            p.circle_filled(c, s * 0.18, Color32::BLACK);
        }
        Thing::Check => {
            p.circle_filled(c, s * 0.4, Color32::from_rgb(70, 140, 240));
            p.add(Shape::line(vec![c + vec2(-0.2, 0.0) * s, c + vec2(-0.05, 0.16) * s, c + vec2(0.2, -0.16) * s], line(0.1, Color32::WHITE)));
        }
        Thing::Zone(flag) => {
            let color = if flag == EXIT { GREEN } else { Color32::from_rgb(90, 160, 240) };
            p.rect_filled(r, 0.0, color.gamma_multiply(0.45));
            letter(if flag == EXIT { "E" } else { "Z" }, Color32::WHITE);
        }
        Thing::Trip(_) => {
            p.rect_filled(r, 0.0, Color32::from_rgb(190, 90, 230).gamma_multiply(0.35));
            p.line_segment([r.left_bottom(), r.right_top()], line(0.05, Color32::from_rgb(220, 150, 250)));
        }
        Thing::Guard(g) => {
            if let Some(way) = g.faces {
                arrow(way, Color32::from_rgb(255, 190, 170));
            }
            if g.waits.is_some() {
                p.circle(c, s * 0.27, Color32::from_rgb(60, 25, 22), line(0.1, RED));
            } else {
                p.circle_filled(c, s * 0.32, RED);
            }
            if g.round.is_some() {
                p.circle_stroke(c, s * 0.43, line(0.05, Color32::from_rgb(255, 190, 170)));
            }
        }
        Thing::Lookout => {
            p.circle_filled(c, s * 0.32, RED);
            p.rect_stroke(r.shrink(s * 0.08), 0.0, line(0.06, RED), StrokeKind::Inside);
        }
        Thing::Way(_, order) => {
            p.circle_stroke(c, s * 0.36, line(0.05, Color32::from_rgb(255, 150, 130)));
            letter(&if order == 0 { "1".into() } else { order.to_string() }, Color32::from_rgb(255, 190, 170));
        }
        Thing::Prize(item, _) => {
            let color = if let Item::Key(k) = item { paint(k) } else { YELLOW };
            let d = s * 0.42;
            p.add(Shape::convex_polygon(vec![c + vec2(0.0, -d), c + vec2(d, 0.0), c + vec2(0.0, d), c + vec2(-d, 0.0)], color, line(0.06, Color32::WHITE)));
            if let Item::Gun(g) = item {
                letter(&(g + 1).to_string(), Color32::BLACK);
            }
        }
        Thing::Item(item) => match item {
            Item::Health(_) => {
                p.rect_filled(r.shrink(s * 0.2), s * 0.1, Color32::WHITE);
                p.line_segment([c - vec2(s * 0.2, 0.0), c + vec2(s * 0.2, 0.0)], line(0.13, RED));
                p.line_segment([c - vec2(0.0, s * 0.2), c + vec2(0.0, s * 0.2)], line(0.13, RED));
            }
            Item::Armour(_) => packed(Color32::from_rgb(90, 150, 245), "A"),
            Item::Grenades(_) => packed(Color32::from_rgb(130, 160, 80), "G"),
            Item::Rounds(g, _) => packed(Color32::from_rgb(185, 180, 130), &(g + 1).to_string()),
            Item::Gun(g) => packed(YELLOW, &(g + 1).to_string()),
            Item::Key(k) => packed(paint(k), ""),
        },
        Thing::Target(_) => {
            p.circle(c, s * 0.26, Color32::from_rgb(225, 105, 30), line(0.1, Color32::BLACK));
            p.circle_stroke(c, s * 0.42, line(0.07, YELLOW));
        }
        Thing::Switch(..) => {
            p.rect_filled(r.shrink(s * 0.15), s * 0.05, Color32::from_rgb(60, 62, 66));
            p.circle_filled(c, s * 0.2, YELLOW);
        }
    }
}

/// The squares from one to the next, each beside the last.
fn between(a: Square, b: Square) -> Vec<Square> {
    let mut at = a;
    let mut all = vec![a];
    while at != b {
        let (dx, dz) = (b.0 - at.0, b.1 - at.1);
        if dx.abs() > dz.abs() { at.0 += dx.signum() } else { at.1 += dz.signum() }
        all.push(at);
    }
    all
}

pub fn canvas(ui: &mut egui::Ui, ed: &mut Editor) {
    let (response, p) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = response.rect;
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("canvas"), rect));
    let (wide, deep) = (ed.level.plan.wide as f32, ed.level.plan.deep as f32);
    if ed.zoom == 0.0 {
        ed.zoom = (rect.width() / (wide + 2.0)).min(rect.height() / (deep + 2.0)).max(3.0);
        ed.middle = vec2(wide / 2.0, deep / 2.0);
    }
    let pointer = response.hover_pos().or_else(|| response.interact_pointer_pos());
    let (scroll, space, moved) = ui.input(|i| (i.smooth_scroll_delta().y, i.key_down(Key::Space), i.pointer.delta()));
    if let Some(at) = pointer.filter(|_| response.hovered() && scroll != 0.0) {
        // What is under the pointer stays there.
        let off = at - rect.center();
        let under = ed.middle + off / ed.zoom;
        ed.zoom = (ed.zoom * (scroll * 0.004).exp()).clamp(3.0, 60.0);
        ed.middle = under - off / ed.zoom;
    }
    if response.dragged_by(egui::PointerButton::Middle) || space && response.dragged() {
        ed.middle -= moved / ed.zoom;
    }
    ed.middle = ed.middle.clamp(egui::Vec2::ZERO, vec2(wide, deep));
    let (zoom, middle) = (ed.zoom, ed.middle);
    let point = |x: f32, z: f32| rect.center() + (vec2(x, z) - middle) * zoom;
    let square = |s: Square| Rect::from_min_size(point(s.0 as f32, s.1 as f32), vec2(zoom, zoom));
    let heart = |s: Square| square(s).center();
    let under = |at: Pos2| {
        let s = middle + (at - rect.center()) / zoom;
        (s.x.floor() as i32, s.y.floor() as i32)
    };
    let hover = pointer.map(under).filter(|s| ed.level.plan.has(*s));
    if !space {
        draw(&response, ui, ed, pointer.map(under));
    }

    // The ground, in one go, and what stands on it.
    let plan = &ed.level.plan;
    let roofs = plan.roofs();
    let mut mesh = Mesh::default();
    let shown = |s: Square| square(s).intersects(rect);
    for (i, (x, z, t)) in plan.all().enumerate() {
        if shown((x, z)) {
            mesh.add_colored_rect(square((x, z)), floor(t, roofs[i]));
        }
    }
    let tint = |mesh: &mut Mesh, s: Square, color: Color32| mesh.add_colored_rect(square(s), color);
    if ed.seen && ed.report.seen.len() == plan.things.len() {
        for ((x, z, _), n) in plan.all().zip(&ed.report.seen).filter(|(_, n)| **n > 0) {
            tint(&mut mesh, (x, z), RED.gamma_multiply((0.10 * *n as f32).min(0.65)));
        }
    }
    if let Some(at) = ed.chosen
        && let thing @ (Thing::Guard(_) | Thing::Lookout) = plan.at(at.0, at.1)
    {
        for (x, z, t) in plan.all() {
            if !matches!(t, Thing::Wall | Thing::Window | Thing::Door(..)) && watches(plan, at, thing, (x, z)) {
                tint(&mut mesh, (x, z), Color32::from_rgb(255, 160, 60).gamma_multiply(0.22));
            }
        }
    }
    p.add(Shape::mesh(mesh));
    if zoom > 9.0 {
        let thin = Stroke::new(1.0, Color32::from_black_alpha(50));
        for x in 0..=plan.wide {
            p.line_segment([point(x as f32, 0.0), point(x as f32, deep)], thin);
        }
        for z in 0..=plan.deep {
            p.line_segment([point(0.0, z as f32), point(wide, z as f32)], thin);
        }
    }
    if ed.route && ed.report.route.len() > 1 {
        p.add(Shape::line(ed.report.route.iter().map(|s| heart(*s)).collect(), Stroke::new((zoom * 0.12).max(1.5), Color32::from_rgb(80, 220, 210).gamma_multiply(0.45))));
    }
    rounds(&p, plan, heart, zoom);
    for (x, z, t) in plan.all().filter(|(x, z, _)| shown((*x, *z))) {
        symbol(&p, square((x, z)), t);
    }
    for note in &ed.report.notes {
        if let Some(at) = note.at {
            p.rect_stroke(square(at).expand(1.0), 2.0, Stroke::new(2.0, if note.grave { RED } else { Color32::from_rgb(240, 180, 60) }), StrokeKind::Outside);
        }
    }
    // Where bots had a hard time.
    for out in &ed.trial.out {
        for (at, much) in &out.hurts {
            p.circle_filled(heart(*at), zoom * (0.25 + much * 0.03).min(1.6), RED.gamma_multiply(0.3));
        }
        for at in &out.deaths {
            let r = square(*at).shrink(zoom * 0.1);
            p.line_segment([r.min, r.max], Stroke::new(3.0, Color32::WHITE));
            p.line_segment([r.right_top(), r.left_bottom()], Stroke::new(3.0, Color32::WHITE));
        }
    }
    if let Some(at) = ed.chosen.or(hover) {
        links(&p, plan, at, heart);
    }
    if let Some(at) = ed.chosen {
        p.rect_stroke(square(at), 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);
    }

    // What letting go would do.
    if let (Some(drag), Some(to)) = (ed.drag, hover) {
        let whole = square(drag.from).union(square(to));
        match ed.tool {
            _ if drag.wipes => {}
            Tool::Block | Tool::Room => {
                p.rect_stroke(whole, 0.0, Stroke::new(2.0, YELLOW), StrokeKind::Inside);
                let size = format!("{} by {} m", ((to.0 - drag.from.0).abs() + 1) * 2, ((to.1 - drag.from.1).abs() + 1) * 2);
                p.text(whole.center_top() - vec2(0.0, 4.0), Align2::CENTER_BOTTOM, size, FontId::proportional(14.0), YELLOW);
            }
            Tool::Choose if drag.from != to => p.arrow(heart(drag.from), heart(to) - heart(drag.from), Stroke::new(2.0, YELLOW)),
            _ => {}
        }
    } else if let Some(at) = hover {
        p.rect_stroke(square(at), 0.0, Stroke::new(1.0, YELLOW), StrokeKind::Inside);
    }
    if let Some(at) = hover {
        let thing = plan.at(at.0, at.1);
        let flag = raises(thing).filter(|f| *f != EXIT).map_or(String::new(), |f| format!(" \"{f}\""));
        let waits = match thing {
            Thing::Door(Some(f), _) | Thing::Guard(Guard { waits: Some(f), .. }) => format!(", waits for \"{f}\""),
            _ => String::new(),
        };
        let text = format!("{}, {}   {}{flag}{waits}", at.0, at.1, draft::name(thing));
        p.text(rect.left_bottom() + vec2(8.0, -6.0), Align2::LEFT_BOTTOM, text, FontId::proportional(14.0), Color32::from_gray(210));
    }
}

/// Who goes round where.
fn rounds(p: &egui::Painter, plan: &Plan, heart: impl Fn(Square) -> Pos2, zoom: f32) {
    let line = Stroke::new((zoom * 0.07).max(1.0), Color32::from_rgb(255, 150, 130).gamma_multiply(0.7));
    for (x, z, t) in plan.all() {
        if let Thing::Guard(Guard { round: Some(n), .. }) = t {
            let ways = plan.round(n);
            p.add(Shape::line([(x, z)].iter().chain(&ways).chain(ways.first()).map(|s| heart(*s)).collect(), line));
        }
    }
}

/// From what happens to all who wait for it.
fn links(p: &egui::Painter, plan: &Plan, at: Square, heart: impl Fn(Square) -> Pos2) {
    let waits = |t: Thing| match t {
        Thing::Door(needs, _) => needs,
        Thing::Guard(g) => g.waits,
        _ => None,
    };
    let thing = plan.at(at.0, at.1);
    let Some(flag) = raises(thing).or(waits(thing)).filter(|f| *f != EXIT) else { return };
    let from = plan.find(|t| raises(t) == Some(flag));
    for to in plan.find(|t| waits(t) == Some(flag)) {
        let near = from.iter().min_by_key(|f| (f.0 - to.0).pow(2) + (f.1 - to.1).pow(2));
        if let Some(near) = near {
            p.arrow(heart(*near), heart(to) - heart(*near), Stroke::new(1.5, YELLOW.gamma_multiply(0.8)));
        }
    }
}

/// What the mouse does on the map.
fn draw(response: &egui::Response, ui: &egui::Ui, ed: &mut Editor, at: Option<Square>) {
    let (left, right, up) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), !i.pointer.primary_down() && !i.pointer.secondary_down()));
    let Some(at) = at else { return };
    if (left || right) && response.contains_pointer() && ed.level.plan.has(at) && ed.drag.is_none() {
        // Whoever was typing is done with it.
        ui.ctx().memory_mut(|m| m.stop_text_input());
        ed.said.clear();
        ed.drag = Some(Drag { from: at, last: at, wipes: right });
        if right {
            draft::clear(&mut ed.level, at);
        } else {
            match ed.tool {
                Tool::Choose => ed.chosen = Some(at),
                Tool::Fill => draft::fill(&mut ed.level, at, ed.brush),
                Tool::Draw => {
                    let new = draft::put(&mut ed.level, at, ed.brush, ed.chosen);
                    if new.is_none() {
                        ed.said = "The outer wall stays closed. The level grows under \"size\", on the right.".into();
                    }
                    if new.is_some_and(|n| !matches!(n, Thing::Wall | Thing::Open | Thing::Roofed | Thing::Raised | Thing::Cover)) {
                        ed.chosen = Some(at);
                    }
                    // A round needs ways: they come next.
                    if let Some(Thing::Guard(Guard { round: Some(_), .. })) = new {
                        ed.brush = Thing::Way(0, 0);
                        ed.said = "Now click where they are to go, one place after the other.".into();
                    }
                }
                Tool::Block | Tool::Room => {}
            }
        }
    }
    let Some(drag) = &mut ed.drag else { return };
    if at != drag.last {
        let path = between(drag.last, at);
        drag.last = at;
        for s in path.into_iter().skip(1) {
            if drag.wipes {
                draft::clear(&mut ed.level, s);
            } else if ed.tool == Tool::Draw && draft::paints(ed.brush) {
                draft::put(&mut ed.level, s, ed.brush, None);
            }
        }
    }
    if up {
        let drag = *drag;
        ed.drag = None;
        match ed.tool {
            _ if drag.wipes => {}
            Tool::Block if draft::paints(ed.brush) => {
                for s in draft::span(drag.from, at) {
                    draft::put(&mut ed.level, s, ed.brush, None);
                }
            }
            Tool::Block => {
                draft::put(&mut ed.level, at, ed.brush, ed.chosen);
            }
            Tool::Room => draft::room(&mut ed.level, drag.from, at),
            Tool::Choose if draft::shift(&mut ed.level, drag.from, at) => ed.chosen = Some(at),
            _ => {}
        }
    }
}
