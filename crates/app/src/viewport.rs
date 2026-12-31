//! The 3D desk inside the window: drawn by threers on egui's own device, shown as a texture.

use std::sync::Arc;

use cab_bridge_scene::{Backdrop, Desk, Orbit, Painter, Part, Pose, Shot};
use cab_bridge_ui::Palette;

use crate::lcd::Lcd;
use crate::twin;

/// The most pixels of the 3D picture. A larger one is drawn at this size and stretched, so a window on
/// a 6K screen stays as smooth as a small one.
const MOST_PIXELS: f32 = 4.0e6;
/// How often it is drawn at most while another program has the focus: the game needs the graphics card.
const BESIDE_THE_GAME: f64 = 0.08;
/// How long the camera takes to another view.
const FLIGHT: f32 = 0.37;

struct Picture {
    painter: Painter,
    texture: egui::TextureId,
    size: [u32; 2],
}

/// On the way to another view.
struct Flight {
    from: Orbit,
    /// How much of the way is done, from 0 to 1.
    done: f32,
}

/// The colours round the desk in the theme of the window.
pub fn backdrop() -> Backdrop {
    let p = Palette::get();
    Backdrop {
        background: twin::scene_color(p.stage),
        floor: twin::scene_color(p.floor),
    }
}

/// What the desk shows in one frame.
pub struct Shown<'a> {
    pub pose: &'a Pose,
    pub backdrop: Backdrop,
    pub lcd: Lcd,
}

pub struct Viewport {
    desk: Desk,
    picture: Option<Picture>,
    shot: Shot,
    /// None until the size of the picture is known.
    orbit: Option<Orbit>,
    /// The flight towards the view of `shot`, while it is under way.
    flight: Option<Flight>,
    /// The view that the page asked for last.
    asked: Option<Shot>,
    /// The size of the picture in pixels.
    size: [f32; 2],
    /// Turned by hand.
    free: bool,
    backdrop: Backdrop,
    /// What the screen of the desk shows.
    lcd: Option<Lcd>,
    /// When the picture was drawn, and whether something changed since.
    drawn_at: f64,
    stale: bool,
}

impl Viewport {
    pub fn new() -> Result<Self, cab_bridge_scene::SceneError> {
        Ok(Self {
            desk: Desk::new()?,
            picture: None,
            shot: Shot::default(),
            orbit: None,
            flight: None,
            asked: None,
            size: [1.0, 1.0],
            free: false,
            backdrop: Backdrop::default(),
            lcd: None,
            drawn_at: 0.0,
            stale: false,
        })
    }

    #[cfg(test)]
    pub fn lcd(&self) -> Option<&Lcd> {
        self.lcd.as_ref()
    }

    pub fn shot(&self) -> Shot {
        self.shot
    }

    /// The view of a page, until the driver chooses another one there.
    pub fn follow(&mut self, shot: Shot) {
        if self.asked.replace(shot) != Some(shot) {
            self.look(shot);
        }
    }

    /// Nothing moves and the camera stands where `shot` puts it.
    pub fn rests_at(&self, shot: Shot) -> bool {
        self.shot == shot && !self.free && self.flight.is_none()
    }

    /// Where a point of the desk is in the picture, from 0 to 1.
    pub fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        let [w, h] = self.size;
        self.orbit?.project(point, w, h)
    }

    pub fn look(&mut self, shot: Shot) {
        self.shot = shot;
        self.free = false;
        self.flight = self.orbit.map(|from| Flight { from, done: 0.0 });
    }

    /// Whether the driver turned the view by hand.
    pub fn turned(&self) -> bool {
        self.free
    }

    /// Draws the desk into the free space. Returns the part that was clicked.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        gpu: &egui_wgpu::RenderState,
        shown: Shown<'_>,
    ) -> Option<Part> {
        let rect = ui.available_rect_before_wrap();
        let full = ui.ctx().pixels_per_point();
        // Without a graphics card the tests would take most of an hour. Their pictures are for people.
        let small = cfg!(test) && std::env::var_os("PICTURES").is_none();
        let most = if small { 1.0e5 } else { MOST_PIXELS };
        let scale = full * (most / (rect.area() * full * full)).sqrt().min(1.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "whole pixels of a window"
        )]
        let side = |points: f32| ((points * scale) as u32).max(1);
        let size = [side(rect.width()), side(rect.height())];
        let [w, h] = size.map(|s| s as f32);
        self.size = [w, h];
        let pointer = ui.allocate_rect(rect, egui::Sense::click_and_drag());

        let resized = self.picture.as_ref().is_none_or(|p| p.size != size);
        if resized {
            self.resize(gpu, size);
        }
        self.stale |= self.update(shown);
        let orbit = self.steer(ui, &pointer, w, h);
        let moved = self.orbit != Some(orbit);
        self.orbit = Some(orbit);

        let camera = orbit.camera(w, h);
        let picture = self.picture.as_mut()?;
        let (now, focused) = ui.input(|i| (i.time, i.focused));
        let wait = self.drawn_at + BESIDE_THE_GAME - now;
        if resized || moved || self.stale && (focused || wait <= 0.0) {
            picture.painter.draw(&mut self.desk, &camera);
            (self.drawn_at, self.stale) = (now, false);
        } else if self.stale {
            let wait = std::time::Duration::from_secs_f64(wait);
            ui.ctx().request_repaint_after(wait);
        }
        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter()
            .image(picture.texture, rect, whole, egui::Color32::WHITE);

        let at = pointer
            .interact_pointer_pos()
            .filter(|_| pointer.clicked())?
            - rect.min;
        self.desk.pick(
            at.x / rect.width() * 2.0 - 1.0,
            1.0 - at.y / rect.height() * 2.0,
            &camera,
        )
    }

    /// Puts what is to be shown on the desk. True when the picture has to be drawn again.
    fn update(&mut self, shown: Shown<'_>) -> bool {
        let Shown {
            pose,
            backdrop,
            lcd,
        } = shown;
        let posed = self.desk.set_pose(pose);
        let other_backdrop = self.backdrop != backdrop;
        if other_backdrop {
            self.backdrop = backdrop;
            self.desk.set_backdrop(backdrop);
        }
        let written = self.lcd.as_ref() != Some(&lcd);
        if written {
            let image = lcd.paint();
            self.desk.set_screen(
                image
                    .pixels()
                    .iter()
                    .flat_map(egui::Color32::to_array)
                    .collect(),
            );
            self.lcd = Some(lcd);
        }
        posed || other_backdrop || written
    }

    /// The camera of this frame: by hand, in flight, or at the chosen view.
    fn steer(&mut self, ui: &egui::Ui, pointer: &egui::Response, w: f32, h: f32) -> Orbit {
        let end = Orbit::new(self.shot, w, h);
        let mut orbit = self.orbit.unwrap_or(end);
        if pointer.double_clicked()
            && let Some(shot) = self.asked
        {
            self.look(shot);
            return orbit;
        }
        let drag = pointer.drag_delta();
        let zoom = if pointer.hovered() {
            ui.input(|i| i.zoom_delta() * (i.smooth_scroll_delta().y * 0.002).exp())
        } else {
            1.0
        };
        if drag != egui::Vec2::ZERO || (zoom - 1.0).abs() > f32::EPSILON {
            let turn = std::f32::consts::TAU / pointer.rect.height();
            orbit.turn(-drag.x * turn, -drag.y * turn);
            orbit.zoom(1.0 / zoom);
            self.free = true;
            self.flight = None;
            return orbit;
        }
        if let Some(flight) = &mut self.flight {
            flight.done += ui.input(|i| i.stable_dt) / FLIGHT;
            if flight.done < 1.0 {
                ui.ctx().request_repaint();
                return flight.from.towards(&end, 1.0 - (1.0 - flight.done).powi(4));
            }
            self.flight = None;
            return end;
        }
        if self.free { orbit } else { end }
    }

    fn resize(&mut self, gpu: &egui_wgpu::RenderState, size: [u32; 2]) {
        let painter = match self.picture.take() {
            Some(old) => {
                gpu.renderer.write().free_texture(&old.texture);
                let mut painter = old.painter;
                painter.resize(size);
                painter
            }
            None => Painter::new(
                Arc::new(gpu.device.clone()),
                Arc::new(gpu.queue.clone()),
                size,
            ),
        };
        let texture = gpu.renderer.write().register_native_texture(
            &gpu.device,
            &painter.picture().view,
            egui_wgpu::wgpu::FilterMode::Linear,
        );
        self.picture = Some(Picture {
            painter,
            texture,
            size,
        });
    }
}
