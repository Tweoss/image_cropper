mod image_bounds;

use std::fs::OpenOptions;
use std::io::Read;
use std::path::PathBuf;

use eframe::egui;
use egui::Image;
use egui::Key;
use egui::Rect;
use egui::Vec2;
use egui_plot::Legend;
use egui_plot::Plot;
use egui_plot::PlotImage;
use egui_plot::PlotPoint;
use image::ImageReader;

use crate::image_bounds::Bounds;

const IMAGE_WIDTH: f32 = 20.0;
const RESIZED_IMAGE_SIZE: u32 = 500;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([350.0, 200.0]),
        ..Default::default()
    };
    let mut args = std::env::args();
    let source = args
        .nth(1)
        .expect("pass directory of images to read as first arg");
    let dest = args.next().expect("pass output directory as second arg");

    eframe::run_native(
        "image cropper",
        options,
        Box::new(|cc| {
            egui_extras::loaders::install_image_loaders(&cc.egui_ctx);
            let mut images: Vec<_> = std::fs::read_dir(source)
                .expect("could not read source dir")
                .map(|f| {
                    let path = f.expect("could not read direntry").path();
                    let mut buffer = Vec::new();
                    OpenOptions::new()
                        .read(true)
                        .open(path.clone())
                        .unwrap_or_else(|_| panic!("could not open {}", path.display()))
                        .read_to_end(&mut buffer)
                        .unwrap();
                    Image::from_uri(format!("file://{}", path.display()))
                })
                .collect();
            images.sort_by_key(|i| i.uri().unwrap().to_string());
            let textures = images.into_iter().collect();
            Ok(Box::new(MyApp {
                textures,
                destination: dest,
                ..Default::default()
            }))
        }),
    )
}

#[derive(Default)]
struct MyApp<'a> {
    bounds: Bounds,
    textures: Vec<Image<'a>>,
    selected_texture_uri: String,
    destination: String,
    message: String,
}

impl<'a> eframe::App for MyApp<'a> {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("controls").show(ctx, |ui| {
            ui.heading("controls");
            if (ui.button("Save").clicked()
                || ctx.input(|i| i.key_pressed(Key::S) || i.key_pressed(Key::A)))
                && let Some(output) = self.save_current_image()
            {
                let disp = output.display().to_string();
                self.message = format!("Saved image to {}", disp);
            }
            if (ui.button("Next").clicked()
                || ctx.input(|i| i.key_pressed(Key::N) || i.key_pressed(Key::A)))
                && let Some((i, _)) = self
                    .textures
                    .iter()
                    .enumerate()
                    .find(|(_, image)| image.uri().unwrap() == self.selected_texture_uri)
            {
                self.selected_texture_uri = self.textures[(i + 1) % self.textures.len()]
                    .uri()
                    .unwrap()
                    .to_owned()
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label("file");
                for f in &self.textures {
                    ui.radio_value(
                        &mut self.selected_texture_uri,
                        f.uri().unwrap().to_string(),
                        f.uri().unwrap(),
                    );
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(&self.message);
            self.textures
                .iter()
                .filter_map(|i| {
                    let texture_poll =
                        i.load_for_size(ctx, Vec2::new(10.0, 10.0))
                            .unwrap_or_else(|e| {
                                panic!("failed to load image {} because {e}", i.uri().unwrap())
                            });
                    let size = texture_poll.size()?;
                    (i.uri().unwrap() == self.selected_texture_uri).then_some(size)
                })
                .for_each(|size| {
                    ui.label(format!("crop: {}", self.get_crop_bounds(size)));
                });
            let res = Plot::new("My Plot")
                .legend(Legend::default())
                .data_aspect(1.0)
                .view_aspect(1.0)
                .allow_drag(false)
                .show(ui, |plot_ui| {
                    self.bounds.ui_plot(plot_ui);
                    self.textures
                        .iter()
                        .filter_map(|i| {
                            let texture_poll = i.load_for_size(ctx, Vec2::new(10.0, 10.0)).unwrap();
                            let texture = texture_poll.texture_id()?;
                            let size = texture_poll.size()?;
                            (i.uri().unwrap() == self.selected_texture_uri)
                                .then_some((texture, size))
                        })
                        .for_each(|(texture, mut size)| {
                            size *= IMAGE_WIDTH / size.x;
                            let image = PlotImage::new(
                                "current_image",
                                texture,
                                PlotPoint::new(0.0, 0.0),
                                size,
                            );
                            plot_ui.image(image);
                        });
                    // plot_ui.pointer_coordinate_drag_delta()
                    let dp_dv = plot_ui.transform().dpos_dvalue();
                    let delta = ctx.input(|i| i.pointer.delta());
                    Vec2::new(delta.x / dp_dv[0] as f32, delta.y / dp_dv[1] as f32)
                });
            self.bounds.handle_input(ctx, res);
        });
    }
}

impl<'a> MyApp<'a> {
    fn save_current_image(&self) -> Option<PathBuf> {
        let path = self.selected_texture_uri.strip_prefix("file://").unwrap();
        // println!("trying to save {path}");

        let img = {
            match ImageReader::open(path)
                .unwrap()
                .with_guessed_format()
                .expect("failed to guess format")
                .decode()
            {
                Ok(t) => t,
                Err(e) => {
                    println!(
                        "called `Result::unwrap()` on an `Err` value {path} {:?} ",
                        &e
                    );
                    return None;
                }
            }
        };
        let size = Vec2::new(img.width() as f32, img.height() as f32);
        let rect = self.get_crop_bounds(size);
        let round_down = |v: f32, min, max| (v.floor().clamp(min, max)) as u32;

        let x = round_down(rect.min.x, 0.0, img.width() as f32);
        let y = round_down(rect.min.y, 0.0, img.height() as f32);
        let width = round_down(rect.width(), 0.0, (img.width() - x) as f32);
        let height = round_down(rect.height(), 0.0, (img.height() - y) as f32);
        // println!("size = {:?}", size);
        // println!("self.bounds.points = {:?}", self.bounds.points);
        // println!("rect = {:?}", rect);
        // println!("{x}, {y}. {width}x{height}");
        let cropped = img.crop_imm(x, y, width, height);
        let path1 = format!("{}/{path}", self.destination);
        cropped
            .resize_exact(
                RESIZED_IMAGE_SIZE,
                RESIZED_IMAGE_SIZE,
                image::imageops::FilterType::Triangle,
            )
            .save(&path1)
            .unwrap_or_else(|_| {
                panic!("could not write to path {path1}. make sure directory exists")
            });
        Some(path1.into())
    }

    fn get_crop_bounds(&self, size: Vec2) -> Rect {
        // We have coordinates in (-10, -size.y/size.x * 10/2) to (10, size.y/size.x * 10/2)
        // We want coordinates in (0, 0) to (size.x, size.y)
        let x_offset = -IMAGE_WIDTH / 2.0;
        let y_offset = size.y / size.x * IMAGE_WIDTH / 2.0;
        let vec2 = Vec2::new(x_offset, y_offset);
        let left_top = (self.bounds.points.left_bottom() - vec2).to_vec2();
        let right_bottom = (self.bounds.points.right_top() - vec2).to_vec2();
        let flip_scale = |v: Vec2| Vec2::new(v.x, -v.y) / IMAGE_WIDTH * size.x;
        Rect::from_min_max(
            flip_scale(left_top).to_pos2(),
            flip_scale(right_bottom).to_pos2(),
        )
    }
}
