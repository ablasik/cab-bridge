//! The 3D desk inside the window: drawn by threers on egui's own device, shown as a texture.

use std::sync::Arc;

use dragon_bridge_scene::{Backdrop, Desk, Orbit, Part, Pose, Shot, composer, threers};
use dragon_bridge_ui::Palette;
use threers::postprocessing::{EffectComposer, Target};
use threers::renderer::Renderer;

use crate::lcd::Lcd;
use crate::twin;

/// What egui samples: already encoded for the screen.
const FORMAT: egui_wgpu::wgpu::TextureFormat = egui_wgpu::wgpu::TextureFormat::Rgba8Unorm;
/// How long the camera takes to another view.
const FLIGHT: f32 = 0.37;

struct Picture {
    renderer: Renderer,
    chain: EffectComposer,
    target: Target,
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

pub struct Viewport {
    desk: Desk,
    picture: Option<Picture>,
    shot: Shot,
    /// None until the size of the picture is known.
    orbit: Option<Orbit>,
    /// To the view of `shot`.
    flight: Option<Flight>,
    /// The view that the page asked for last.
    asked: Option<Shot>,
    /// The size of the picture in pixels.
    size: [f32; 2],
    /// Turned by hand.
    pub free: bool,
    backdrop: Backdrop,
    /// What the screen of the desk shows.
    lcd: Option<Lcd>,
}

impl Viewport {
    pub fn new() -> Result<Self, dragon_bridge_scene::Error> {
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

    /// Draws the desk into the free space. Returns the part that was clicked.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        gpu: &egui_wgpu::RenderState,
        pose: &Pose,
        backdrop: Backdrop,
        lcd: Lcd,
    ) -> Option<Part> {
        let rect = ui.available_rect_before_wrap();
        let scale = ui.ctx().pixels_per_point();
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
        let mut changed = self.desk.set_pose(pose) || resized;
        if self.backdrop != backdrop {
            self.backdrop = backdrop;
            self.desk.set_backdrop(backdrop);
            changed = true;
        }
        if self.lcd.as_ref() != Some(&lcd) {
            let image = lcd.paint();
            self.desk
                .set_screen(image.pixels().iter().flat_map(|p| p.to_array()).collect());
            self.lcd = Some(lcd);
            changed = true;
        }
        let orbit = self.steer(ui, &pointer, w, h);
        changed |= self.orbit != Some(orbit);
        self.orbit = Some(orbit);

        let camera = orbit.camera(w, h);
        let picture = self.picture.as_mut()?;
        if changed {
            let target = picture.target.clone();
            picture.chain.render_to_target(
                &mut picture.renderer,
                &mut self.desk.scene,
                &camera,
                target,
            );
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
        if drag != egui::Vec2::ZERO || zoom != 1.0 {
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

    fn resize(&mut self, gpu: &egui_wgpu::RenderState, size @ [w, h]: [u32; 2]) {
        let mut renderer = match self.picture.take() {
            Some(old) => {
                gpu.renderer.write().free_texture(&old.texture);
                let mut renderer = old.renderer;
                renderer.resize(w, h);
                renderer
            }
            None => Renderer::new_lazy(
                Arc::new(gpu.device.clone()),
                Arc::new(gpu.queue.clone()),
                FORMAT,
                w,
                h,
            ),
        };
        let mut chain = composer(w, h);
        chain.set_screen_format(FORMAT);
        let target = Target::new(&mut renderer, w, h, FORMAT);
        let texture = gpu.renderer.write().register_native_texture(
            &gpu.device,
            &target.render_target().color_view,
            egui_wgpu::wgpu::FilterMode::Linear,
        );
        self.picture = Some(Picture {
            renderer,
            chain,
            target,
            texture,
            size,
        });
    }
}
