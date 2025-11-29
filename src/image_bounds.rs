use egui::{Color32, Context, Id, Pos2, Rect, Ui, Vec2};
use egui_plot::{Line, PlotResponse, PlotUi, Points};

const DRAGGABLES: [&str; 2] = ["P0", "P1"];

pub struct Bounds {
    pub points: Rect,
    dragging_item: Option<&'static str>,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            points: Rect::from_min_max(Pos2::new(-10.0, -10.0), Pos2::new(10.0, 10.0)),
            dragging_item: Default::default(),
        }
    }
}

impl Bounds {
    pub fn ui_plot(&self, plot_ui: &mut PlotUi) {
        let mut handle_point = |c: Pos2, name: &'static str, color: Color32| {
            let point = Points::new(name, vec![[c.x as f64, c.y as f64]])
                .color(color)
                .radius(6.0)
                .name(name)
                .id(name);
            plot_ui.points(point);
        };
        handle_point(self.points.left_top(), DRAGGABLES[0], Color32::RED);
        handle_point(self.points.right_bottom(), DRAGGABLES[1], Color32::RED);
        let lines = [
            self.points.left_top(),
            self.points.right_top(),
            self.points.right_bottom(),
            self.points.left_bottom(),
            self.points.left_top(),
        ]
        .map(|v| [v.x as f64, v.y as f64]);
        plot_ui.line(Line::new("Line A", lines.to_vec()).color(Color32::RED));
    }

    pub fn handle_input(&mut self, ctx: &Context, plot_response: PlotResponse<Vec2>) {
        if ctx.input(|i| i.pointer.primary_released()) {
            self.dragging_item = None;
        }

        if ctx.input(|i| !i.pointer.any_down() && i.modifiers.ctrl) {
            let d = plot_response.inner.y;
            self.points = self.points.scale_from_center(f32::exp(d / 10.0));
        } else if ctx.input(|i| !i.pointer.any_down() && i.modifiers.shift) {
            self.points
                .set_center(self.points.center() + plot_response.inner);
        }

        if ctx.input(|i| i.pointer.primary_down())
            && self.dragging_item.is_none()
            && let Some(id) = plot_response.hovered_plot_item
            && let Some(name) = DRAGGABLES.iter().find(|n| Id::new(n) == id)
        {
            self.dragging_item = Some(*name);
        }

        if let Some(name) = self.dragging_item {
            let delta = plot_response.inner;
            let (dx, dy) = match name {
                v if v == DRAGGABLES[0] => (-delta.x, -delta.y),
                v if v == DRAGGABLES[1] => (delta.x, delta.y),
                _ => unreachable!(),
            };
            self.points.min.x -= dx;
            self.points.min.y -= dy;
            self.points.max.x += dx;
            self.points.max.y += dy;
            let center = self.points.center();
            let min = self.points.width().min(self.points.height());
            self.points.set_width(min);
            self.points.set_height(min);
            self.points.set_center(center);
        }
    }
}

impl From<Rect> for Bounds {
    fn from(value: Rect) -> Self {
        Self {
            points: value,
            dragging_item: None,
        }
    }
}
