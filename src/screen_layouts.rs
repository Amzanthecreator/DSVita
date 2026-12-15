use crate::core::graphics::gpu::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use crate::math;
use crate::presenter::{PRESENTER_SCREEN_HEIGHT, PRESENTER_SCREEN_WIDTH};
use crate::settings::{ListInner, SettingValue};
use ini::{Properties, SectionSetter};
use nalgebra::{Matrix3, Vector2, Vector3};
use std::f32::consts::PI;
use std::ffi::CString;
use std::path::PathBuf;
use std::str::FromStr;

// ---- "Map Overlay" layout settings (KH 358/2 Days mini map) ----
/// Name of the built-in layout that shows only a cropped piece of the bottom screen.
const MAP_LAYOUT_NAME: &str = "Map Overlay";
/// Piece of the bottom screen to show: x, y, width, height in DS pixels (screen is 256x192).
/// If the map box edge looks cut off or shows a frame, nudge these by a few pixels.
const MAP_CROP: [u16; 4] = [103, 53, 122, 84];
/// Size of the map box relative to the top screen's scale (0.4 = 40%).
const MAP_BOX_SCALE: f32 = 0.4;
/// Gap between the map box and the top screen's top/right edge, in DS pixels.
const MAP_BOX_MARGIN: f32 = 4.0;
/// Opacity of the map box (1.0 = fully opaque, 0.5 = half transparent).
const MAP_BOX_ALPHA: f32 = 0.8;

fn get_predefined_layouts() -> Vec<(&'static str, [[f32; 9]; 4], f32)> {
    let mut layouts = Vec::new();

    {
        let guest_width = PRESENTER_SCREEN_WIDTH as f32 / 2.0;
        let width_scale = guest_width / DISPLAY_WIDTH as f32;
        let guest_height = DISPLAY_HEIGHT as f32 * width_scale;
        let height_remaining_space = PRESENTER_SCREEN_HEIGHT as f32 - guest_height;
        let mtx = Matrix3::new_translation(&Vector2::new(0.0, height_remaining_space / 2.0))
            * Matrix3::new_translation(&Vector2::new(guest_width / 2.0, guest_height / 2.0))
            * Matrix3::new_scaling(width_scale);
        let b_trans = Matrix3::new_translation(&Vector2::new(guest_width, 0.0));

        layouts.push(("Side by side", [mtx, b_trans * mtx], 1.0));
    }

    {
        let half_width = PRESENTER_SCREEN_WIDTH as f32 / 2.0;
        let full_height_scale = PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_WIDTH as f32;
        let guest_height = DISPLAY_HEIGHT as f32 * full_height_scale;
        let half_width_space = half_width - guest_height;
        let mtx = Matrix3::new_translation(&Vector2::new(guest_height / 2.0 + half_width_space, PRESENTER_SCREEN_HEIGHT as f32 / 2.0))
            * Matrix3::new_rotation(PI + PI / 2.0)
            * Matrix3::new_scaling(full_height_scale);
        let b_trans = Matrix3::new_translation(&Vector2::new(guest_height, 0.0));

        layouts.push(("Rotate", [mtx, b_trans * mtx], 1.0));
    }

    {
        let full_height_scale = PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_HEIGHT as f32;
        let guest_top_width = DISPLAY_WIDTH as f32 * full_height_scale;
        let width_remaining_space = PRESENTER_SCREEN_WIDTH as f32 - guest_top_width;
        let top_mtx = Matrix3::new_translation(&Vector2::new(guest_top_width / 2.0 + width_remaining_space / 2.0, PRESENTER_SCREEN_HEIGHT as f32 / 2.0)) * Matrix3::new_scaling(full_height_scale);
        let wide_screen_coefficient = PRESENTER_SCREEN_WIDTH as f32 / guest_top_width;

        layouts.push((
            "Single",
            [top_mtx, Matrix3::new_translation(&Vector2::new(-(PRESENTER_SCREEN_WIDTH as f32), -(PRESENTER_SCREEN_HEIGHT as f32)))],
            wide_screen_coefficient,
        ));
    }

    {
        let full_height_scale = PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_HEIGHT as f32;
        let guest_top_width = DISPLAY_WIDTH as f32 * full_height_scale;
        let width_remaining_space = PRESENTER_SCREEN_WIDTH as f32 - guest_top_width;
        let guest_bottom_scale = width_remaining_space / DISPLAY_WIDTH as f32;
        let guest_bottom_height = DISPLAY_HEIGHT as f32 * guest_bottom_scale;
        let height_remaining_space = PRESENTER_SCREEN_HEIGHT as f32 - guest_bottom_height;
        let top_mtx = Matrix3::new_translation(&Vector2::new(guest_top_width / 2.0, PRESENTER_SCREEN_HEIGHT as f32 / 2.0)) * Matrix3::new_scaling(full_height_scale);
        let bottom_mtx =
            Matrix3::new_translation(&Vector2::new(width_remaining_space / 2.0 + guest_top_width, guest_bottom_height / 2.0 + height_remaining_space / 2.0)) * Matrix3::new_scaling(guest_bottom_scale);

        layouts.push(("Focus", [top_mtx, bottom_mtx], 1.0));
    }

    {
        let full_height_scale = PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_HEIGHT as f32;
        let guest_top_width = DISPLAY_WIDTH as f32 * full_height_scale;
        let width_remaining_space = PRESENTER_SCREEN_WIDTH as f32 - guest_top_width;
        let top_mtx = Matrix3::new_translation(&Vector2::new(guest_top_width / 2.0 + width_remaining_space / 2.0, PRESENTER_SCREEN_HEIGHT as f32 / 2.0)) * Matrix3::new_scaling(full_height_scale);
        let bottom_mtx = Matrix3::new_translation(&Vector2::new(
            (PRESENTER_SCREEN_WIDTH as usize - DISPLAY_WIDTH) as f32,
            (PRESENTER_SCREEN_HEIGHT as usize - DISPLAY_HEIGHT) as f32,
        )) * Matrix3::new_translation(&Vector2::new(DISPLAY_WIDTH as f32 / 2.0, DISPLAY_HEIGHT as f32 / 2.0));
        let wide_screen_coefficient = PRESENTER_SCREEN_WIDTH as f32 / guest_top_width;

        layouts.push(("Focus Overlap", [top_mtx, bottom_mtx], wide_screen_coefficient));
    }

    {
        let full_height_scale = PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_HEIGHT as f32;
        let full_width_scale = PRESENTER_SCREEN_WIDTH as f32 / DISPLAY_WIDTH as f32;
        let guest_top_width = DISPLAY_WIDTH as f32 * full_width_scale;
        let guest_top_height = DISPLAY_HEIGHT as f32 * full_height_scale;
        let top_mtx = Matrix3::new_translation(&Vector2::new(guest_top_width / 2.0, guest_top_height / 2.0)) * Matrix3::new_nonuniform_scaling(&Vector2::new(full_width_scale, full_height_scale));
        let bottom_mtx = Matrix3::new_translation(&Vector2::new(
            (PRESENTER_SCREEN_WIDTH as usize - DISPLAY_WIDTH) as f32,
            (PRESENTER_SCREEN_HEIGHT as usize - DISPLAY_HEIGHT) as f32,
        )) * Matrix3::new_translation(&Vector2::new(DISPLAY_WIDTH as f32 / 2.0, DISPLAY_HEIGHT as f32 / 2.0));

        layouts.push(("Stretch Overlap", [top_mtx, bottom_mtx], 1.0));
    }

    {
        let half_height = PRESENTER_SCREEN_HEIGHT as f32 / 2.0;
        let half_width = PRESENTER_SCREEN_WIDTH as f32 / 2.0;
        let half_height_scale = half_height / DISPLAY_HEIGHT as f32;
        let mtx = Matrix3::new_translation(&Vector2::new(half_width, half_height / 2.0)) * Matrix3::new_scaling(half_height_scale);

        layouts.push(("Vertical", [mtx, Matrix3::new_translation(&Vector2::new(0.0, half_height)) * mtx], 1.0));
    }

    {
        let half_width = PRESENTER_SCREEN_WIDTH as f32 / 2.0;
        let full_height_scale = (PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_WIDTH as f32).floor();
        let guest_width = DISPLAY_WIDTH as f32 * full_height_scale;
        let guest_height = DISPLAY_HEIGHT as f32 * full_height_scale;
        let half_width_remaining_space = half_width - guest_height;
        let height_remaining_space = PRESENTER_SCREEN_HEIGHT as f32 - guest_width;
        let mtx = Matrix3::new_translation(&Vector2::new(guest_height / 2.0 + half_width_remaining_space, guest_width / 2.0 + height_remaining_space / 2.0))
            * Matrix3::new_rotation(PI + PI / 2.0)
            * Matrix3::new_scaling(full_height_scale);
        let b_trans = Matrix3::new_translation(&Vector2::new(guest_height, 0.0));

        layouts.push(("Int Rotate", [mtx, b_trans * mtx], 1.0));
    }

    {
        let full_height_scale = PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_HEIGHT as f32;
        let width_scale = 3.0;
        let guest_top_width = DISPLAY_WIDTH as f32 * width_scale;
        let guest_top_height = DISPLAY_HEIGHT as f32 * full_height_scale;
        let width_remaining_space = PRESENTER_SCREEN_WIDTH as f32 - guest_top_width;
        let height_remaining_space = PRESENTER_SCREEN_HEIGHT as f32 - guest_top_height;
        let top_mtx = Matrix3::new_translation(&Vector2::new(
            guest_top_width / 2.0 + width_remaining_space / 2.0,
            guest_top_height / 2.0 + height_remaining_space / 2.0,
        )) * Matrix3::new_nonuniform_scaling(&Vector2::new(width_scale, full_height_scale));
        let bottom_mtx = Matrix3::new_translation(&Vector2::new(
            (PRESENTER_SCREEN_WIDTH as usize - DISPLAY_WIDTH) as f32,
            (PRESENTER_SCREEN_HEIGHT as usize - DISPLAY_HEIGHT) as f32,
        )) * Matrix3::new_translation(&Vector2::new(DISPLAY_WIDTH as f32 / 2.0, DISPLAY_HEIGHT as f32 / 2.0));

        layouts.push(("Int Focus Overlap", [top_mtx, bottom_mtx], 1.0));
    }

    {
        // "Map Overlay": top screen at full height, centered; only a cropped piece of the
        // bottom screen (the mini map, see MAP_CROP) is drawn small in the top right corner.
        // Kept last so the indices of the other layouts do not change.
        let full_height_scale = PRESENTER_SCREEN_HEIGHT as f32 / DISPLAY_HEIGHT as f32;
        let guest_top_width = DISPLAY_WIDTH as f32 * full_height_scale;
        let width_remaining_space = PRESENTER_SCREEN_WIDTH as f32 - guest_top_width;
        let top_mtx = Matrix3::new_translation(&Vector2::new(guest_top_width / 2.0 + width_remaining_space / 2.0, PRESENTER_SCREEN_HEIGHT as f32 / 2.0)) * Matrix3::new_scaling(full_height_scale);

        let map_scale = full_height_scale * MAP_BOX_SCALE;
        let map_width = MAP_CROP[2] as f32 * map_scale;
        let map_height = MAP_CROP[3] as f32 * map_scale;
        let margin = MAP_BOX_MARGIN * full_height_scale;
        let top_screen_right = width_remaining_space / 2.0 + guest_top_width;
        // The quad is the full 256x192 screen; scale it down to the crop's size and aspect
        let bottom_mtx = Matrix3::new_translation(&Vector2::new(top_screen_right - margin - map_width / 2.0, margin + map_height / 2.0))
            * Matrix3::new_nonuniform_scaling(&Vector2::new(map_width / DISPLAY_WIDTH as f32, map_height / DISPLAY_HEIGHT as f32));

        // Widescreen coefficient 1.0 keeps the widescreen 3D hack off for this layout
        layouts.push((MAP_LAYOUT_NAME, [top_mtx, bottom_mtx], 1.0));
    }

    layouts
        .iter()
        .map(|(name, mtxs, wide_screen_coefficient)| {
            let flatten = |mtx: &Matrix3<f32>| [mtx[0], mtx[1], mtx[2], mtx[3], mtx[4], mtx[5], mtx[6], mtx[7], mtx[8]];
            (
                *name,
                [flatten(&mtxs[0]), flatten(&mtxs[1]), flatten(&mtxs[0].try_inverse().unwrap()), flatten(&mtxs[1].try_inverse().unwrap())],
                *wide_screen_coefficient,
            )
        })
        .collect()
}

pub struct ScreenLayouts {
    predefined: Vec<(&'static str, [[f32; 9]; 4], f32)>,
    custom: Vec<CustomLayout>,
    overlays_dir: PathBuf,
}

impl ScreenLayouts {
    pub fn new() -> Self {
        ScreenLayouts {
            predefined: get_predefined_layouts(),
            custom: Vec::new(),
            overlays_dir: PathBuf::new(),
        }
    }

    pub fn populate_custom_layouts(&mut self, custom_layouts: &[CustomLayout]) {
        self.custom = custom_layouts.to_vec();
    }

    pub fn set_overlays_dir(&mut self, dir: PathBuf) {
        self.overlays_dir = dir;
    }

    /// Resolved path of the layout's overlay PNG, if it has one.
    fn overlay_path(&self, index: usize) -> Option<PathBuf> {
        let predefined = self.predefined.len();
        if index < predefined {
            return None;
        }
        self.custom[index - predefined].overlay.as_ref().map(|name| self.overlays_dir.join(name))
    }

    /// Piece of the bottom screen (x, y, width, height in DS pixels) this layout shows,
    /// or `None` when the whole bottom screen is shown.
    fn crop(&self, index: usize) -> Option<[u16; 4]> {
        if index < self.predefined.len() && self.predefined[index].0 == MAP_LAYOUT_NAME {
            Some(MAP_CROP)
        } else {
            None
        }
    }

    fn convert_custom_layout(&self, index: usize) -> [[f32; 9]; 4] {
        let layout = &self.custom[index];

        let create_mtx = |index: usize| {
            let width_scale = layout.sizes[index].0 as f32 / DISPLAY_WIDTH as f32;
            let height_scale = layout.sizes[index].1 as f32 / DISPLAY_HEIGHT as f32;
            let rot = layout.rotation[index] as f32;
            let pos = Vector3::new(-(DISPLAY_WIDTH as f32 / 2.0), -(DISPLAY_HEIGHT as f32 / 2.0), 1.0);
            let mtx = Matrix3::new_rotation(PI / 180.0 * rot) * Matrix3::new_nonuniform_scaling(&Vector2::new(width_scale, height_scale));
            let pos = mtx * pos;
            let x_trans = layout.pos[index].0 as f32;
            let y_trans = layout.pos[index].1 as f32;
            Matrix3::new_translation(&Vector2::new(x_trans, y_trans)) * Matrix3::new_translation(&Vector2::new(pos.x.abs(), pos.y.abs())) * mtx
        };

        let mtx_top = create_mtx(0);
        let mtx_bottom = create_mtx(1);

        let flatten = |mtx: &Matrix3<f32>| [mtx[0], mtx[1], mtx[2], mtx[3], mtx[4], mtx[5], mtx[6], mtx[7], mtx[8]];
        [
            flatten(&mtx_top),
            flatten(&mtx_bottom),
            flatten(&mtx_top.try_inverse().unwrap_or_default()),
            flatten(&mtx_bottom.try_inverse().unwrap_or_default()),
        ]
    }

    pub fn len(&self) -> usize {
        self.predefined.len() + self.custom.len()
    }

    pub fn get_name(&self, index: usize) -> &str {
        if index < self.predefined.len() {
            self.predefined[index].0
        } else {
            let index = index - self.predefined.len();
            &self.custom[index].name
        }
    }

    pub fn wide_screen_coefficient(&self, index: usize) -> f32 {
        if index < self.predefined.len() {
            self.predefined[index].2
        } else {
            let index = index - self.predefined.len();
            self.custom[index].wide_screen_coefficient
        }
    }

    pub fn get(&self, index: usize) -> [[f32; 9]; 4] {
        if index < self.predefined.len() {
            self.predefined[index].1
        } else {
            let index = index - self.predefined.len();
            self.convert_custom_layout(index)
        }
    }
}

const SCALE_FACTORS: [f32; 8] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

pub struct ScreenLayout {
    pub index: usize,
    pub swap: bool,
    top_scale_index: usize,
    bottom_scale_index: usize,
    overlap: bool,
    pub wide_screen_coefficient: f32,
    pub overlay_path: Option<PathBuf>,
    screen_top: [f32; 16],
    screen_bottom: [f32; 16],
    bottom_inverse_mtx: [f32; 9],
    // Piece of the bottom screen that is shown (x, y, w, h in DS pixels), None = all of it
    bottom_crop: Option<[u16; 4]>,
}

impl ScreenLayout {
    pub fn scale_settings_value() -> SettingValue {
        SettingValue::List(ListInner::new(3, SCALE_FACTORS.iter().map(|factor| format!("{}%", (factor * 100.0) as u8)).collect()))
    }

    fn scale_matrix(factor: f32) -> [f32; 9] {
        [factor, 0.0, 0.0, 0.0, factor, 0.0, 0.0, 0.0, 1.0]
    }

    pub fn new(screen_layouts: &ScreenLayouts, mut index: usize, swap: bool, top_scale_index: usize, bottom_scale_index: usize) -> Self {
        const GUEST_DISPLAY_DIM_MTX: [[f32; 3]; 4] = [
            [-(DISPLAY_WIDTH as f32 / 2.0), -(DISPLAY_HEIGHT as f32 / 2.0), 1.0],
            [DISPLAY_WIDTH as f32 / 2.0, -(DISPLAY_HEIGHT as f32 / 2.0), 1.0],
            [DISPLAY_WIDTH as f32 / 2.0, DISPLAY_HEIGHT as f32 / 2.0, 1.0],
            [-(DISPLAY_WIDTH as f32 / 2.0), DISPLAY_HEIGHT as f32 / 2.0, 1.0],
        ];
        if index >= screen_layouts.len() {
            index = 0;
        }
        let mtxs = screen_layouts.get(index);
        let mut a_mtx = mtxs[0];
        let mut b_mtx = mtxs[1];

        let top_scale_mtx = Self::scale_matrix(SCALE_FACTORS[top_scale_index]);
        let bottom_scale_mtx = Self::scale_matrix(SCALE_FACTORS[bottom_scale_index]);

        unsafe {
            math::matmul3(a_mtx.as_ptr() as _, top_scale_mtx.as_ptr() as _, a_mtx.as_mut_ptr());
            math::matmul3(b_mtx.as_ptr() as _, bottom_scale_mtx.as_ptr() as _, b_mtx.as_mut_ptr());
        }

        let mut screen_top = [[0.0; 3]; 4];
        let mut screen_bottom = [[0.0; 3]; 4];
        let mut bottom_inverse_mtx = mtxs[if swap { 2 } else { 3 }];

        unsafe {
            let inverse_scale_mtx = Self::scale_matrix(1.0 / SCALE_FACTORS[if swap { top_scale_index } else { bottom_scale_index }]);
            math::matmul3(inverse_scale_mtx.as_ptr() as _, bottom_inverse_mtx.as_ptr() as _, bottom_inverse_mtx.as_mut_ptr());
        }

        let overlap = unsafe {
            for i in 0..GUEST_DISPLAY_DIM_MTX.len() {
                math::matvec3(a_mtx.as_ptr() as _, GUEST_DISPLAY_DIM_MTX[i].as_ptr() as _, screen_top[i].as_mut_ptr());
                math::matvec3(b_mtx.as_ptr() as _, GUEST_DISPLAY_DIM_MTX[i].as_ptr() as _, screen_bottom[i].as_mut_ptr());
            }

            let overlap = ((screen_bottom[0][0].round() > screen_top[0][0].round() && screen_bottom[0][0].round() < screen_top[1][0].round())
                || (screen_bottom[1][0].round() > screen_top[0][0].round() && screen_bottom[1][0].round() < screen_top[1][0].round())
                || (screen_bottom[2][0].round() > screen_top[0][0] && screen_bottom[2][0].round() < screen_top[1][0].round())
                || (screen_bottom[3][0].round() > screen_top[0][0] && screen_bottom[0][0].round() < screen_top[3][0].round()))
                && ((screen_bottom[0][1].round() > screen_top[0][1].round() && screen_bottom[0][1].round() < screen_top[1][1].round())
                    || (screen_bottom[1][1].round() > screen_top[0][1].round() && screen_bottom[1][1].round() < screen_top[1][1].round())
                    || (screen_bottom[2][1].round() > screen_top[0][1].round() && screen_bottom[2][1].round() < screen_top[1][1].round())
                    || (screen_bottom[3][1].round() > screen_top[0][1].round() && screen_bottom[0][1].round() < screen_top[3][1].round()));

            for i in 0..GUEST_DISPLAY_DIM_MTX.len() {
                screen_top[i][0] = screen_top[i][0] / PRESENTER_SCREEN_WIDTH as f32 * 2.0 - 1.0;
                screen_top[i][1] = 1.0 - screen_top[i][1] / PRESENTER_SCREEN_HEIGHT as f32 * 2.0;
                screen_bottom[i][0] = screen_bottom[i][0] / PRESENTER_SCREEN_WIDTH as f32 * 2.0 - 1.0;
                screen_bottom[i][1] = 1.0 - screen_bottom[i][1] / PRESENTER_SCREEN_HEIGHT as f32 * 2.0;
            }

            overlap
        };

        let mut layout = ScreenLayout {
            index,
            swap,
            top_scale_index,
            bottom_scale_index,
            overlap,
            wide_screen_coefficient: screen_layouts.wide_screen_coefficient(index),
            overlay_path: screen_layouts.overlay_path(index),
            screen_top: [
                screen_top[0][0],
                screen_top[0][1],
                0.0,
                1.0,
                screen_top[1][0],
                screen_top[1][1],
                1.0,
                1.0,
                screen_top[2][0],
                screen_top[2][1],
                1.0,
                0.0,
                screen_top[3][0],
                screen_top[3][1],
                0.0,
                0.0,
            ],
            screen_bottom: [
                screen_bottom[0][0],
                screen_bottom[0][1],
                0.0,
                1.0,
                screen_bottom[1][0],
                screen_bottom[1][1],
                1.0,
                1.0,
                screen_bottom[2][0],
                screen_bottom[2][1],
                1.0,
                0.0,
                screen_bottom[3][0],
                screen_bottom[3][1],
                0.0,
                0.0,
            ],
            bottom_inverse_mtx,
            bottom_crop: screen_layouts.crop(index),
        };
        layout.apply_bottom_crop();
        layout
    }

    /// Narrows the texture coordinates of the quad that shows the DS bottom screen to the
    /// crop rectangle, so only that piece is drawn (stretched over the whole quad).
    fn apply_bottom_crop(&mut self) {
        let Some([crop_x, crop_y, crop_w, crop_h]) = self.bottom_crop else {
            return;
        };
        let u_left = crop_x as f32 / DISPLAY_WIDTH as f32;
        let u_right = (crop_x + crop_w) as f32 / DISPLAY_WIDTH as f32;
        // In the quads above v is 1.0 at the top edge of the screen and 0.0 at the bottom edge
        let v_top = 1.0 - crop_y as f32 / DISPLAY_HEIGHT as f32;
        let v_bottom = 1.0 - (crop_y + crop_h) as f32 / DISPLAY_HEIGHT as f32;

        // The DS bottom screen is drawn in the "top" quad while the screens are swapped.
        // Vertex order: top-left, top-right, bottom-right, bottom-left, each (x, y, u, v).
        let quad = if self.swap { &mut self.screen_top } else { &mut self.screen_bottom };
        quad[2] = u_left;
        quad[3] = v_top;
        quad[6] = u_right;
        quad[7] = v_top;
        quad[10] = u_right;
        quad[11] = v_bottom;
        quad[14] = u_left;
        quad[15] = v_bottom;
    }

    pub fn apply_settings_event(&self, screen_layouts: &ScreenLayouts, offset: i8, swap: bool, top_screen_scale_offset: i8, bottom_screen_scale_offset: i8) -> ScreenLayout {
        ScreenLayout::new(
            screen_layouts,
            ((screen_layouts.len() as isize + (self.index as isize + offset as isize)) % screen_layouts.len() as isize) as usize,
            self.swap ^ swap,
            ((SCALE_FACTORS.len() as isize + (self.top_scale_index as isize + top_screen_scale_offset as isize)) % SCALE_FACTORS.len() as isize) as usize,
            ((SCALE_FACTORS.len() as isize + (self.bottom_scale_index as isize + bottom_screen_scale_offset as isize)) % SCALE_FACTORS.len() as isize) as usize,
        )
    }

    pub fn normalize_touch_points(&self, x: i16, y: i16) -> (i16, i16) {
        let mut touch_points = [x as f32, y as f32, 1.0];
        unsafe { math::matvec3(self.bottom_inverse_mtx.as_ptr() as _, touch_points.as_ptr() as _, touch_points.as_mut_ptr() as _) };
        if let Some([crop_x, crop_y, crop_w, crop_h]) = self.bottom_crop {
            // The quad shows only the crop rectangle, so map its local coordinates into it
            let local_x = touch_points[0] + DISPLAY_WIDTH as f32 / 2.0;
            let local_y = touch_points[1] + DISPLAY_HEIGHT as f32 / 2.0;
            return (
                (crop_x as f32 + local_x / DISPLAY_WIDTH as f32 * crop_w as f32) as i16,
                (crop_y as f32 + local_y / DISPLAY_HEIGHT as f32 * crop_h as f32) as i16,
            );
        }
        (touch_points[0] as i16 + DISPLAY_WIDTH as i16 / 2, touch_points[1] as i16 + DISPLAY_HEIGHT as i16 / 2)
    }

    pub fn get_screen_top(&self) -> (&[f32; 16], f32, bool) {
        if self.swap {
            (&self.screen_bottom, if self.bottom_crop.is_some() { MAP_BOX_ALPHA } else if self.overlap { 0.5 } else { 1.0 }, false)
        } else {
            (&self.screen_top, 1.0, true)
        }
    }

    pub fn get_screen_bottom(&self) -> (&[f32; 16], f32, bool) {
        if self.swap {
            (&self.screen_top, 1.0, true)
        } else {
            (&self.screen_bottom, if self.bottom_crop.is_some() { MAP_BOX_ALPHA } else if self.overlap { 0.5 } else { 1.0 }, false)
        }
    }
}

#[derive(Clone)]
pub struct CustomLayout {
    pub name: String,
    pub sizes: [(u16, u16); 2],
    pub pos: [(u16, u16); 2],
    pub rotation: [u16; 2],
    pub wide_screen_coefficient: f32,
    /// File name (under the overlays dir) of an optional full-screen PNG drawn
    /// behind the two screens. `None` = no overlay.
    pub overlay: Option<String>,
}

impl CustomLayout {
    pub fn name_c_str(&self) -> CString {
        CString::from_str(&self.name).unwrap()
    }

    /// The four corners (top-left, top-right, bottom-right, bottom-left) of a
    /// screen in presenter-screen pixel space, applying the same size/rotation/
    /// position transform used when actually rendering the layout. Used by the
    /// layout-editor preview so it stays faithful to the real output.
    pub fn screen_corners(&self, index: usize) -> [(f32, f32); 4] {
        let width_scale = self.sizes[index].0 as f32 / DISPLAY_WIDTH as f32;
        let height_scale = self.sizes[index].1 as f32 / DISPLAY_HEIGHT as f32;
        let rot = self.rotation[index] as f32;
        let mtx = Matrix3::new_rotation(PI / 180.0 * rot) * Matrix3::new_nonuniform_scaling(&Vector2::new(width_scale, height_scale));
        let top_left = mtx * Vector3::new(-(DISPLAY_WIDTH as f32 / 2.0), -(DISPLAY_HEIGHT as f32 / 2.0), 1.0);
        let trans = Matrix3::new_translation(&Vector2::new(self.pos[index].0 as f32, self.pos[index].1 as f32)) * Matrix3::new_translation(&Vector2::new(top_left.x.abs(), top_left.y.abs())) * mtx;
        let hw = DISPLAY_WIDTH as f32 / 2.0;
        let hh = DISPLAY_HEIGHT as f32 / 2.0;
        let corner = |x: f32, y: f32| {
            let p = trans * Vector3::new(x, y, 1.0);
            (p.x, p.y)
        };
        [corner(-hw, -hh), corner(hw, -hh), corner(hw, hh), corner(-hw, hh)]
    }

    pub fn width_str(&self, index: usize) -> String {
        self.sizes[index].0.to_string()
    }

    pub fn width_c_str(&self, index: usize) -> CString {
        CString::from_str(&self.width_str(index)).unwrap()
    }

    pub fn set_width(&mut self, index: usize, width: &str) -> bool {
        match width.parse::<u16>() {
            Ok(value) => {
                self.sizes[index].0 = value;
                true
            }
            Err(_) => false,
        }
    }

    pub fn height_str(&self, index: usize) -> String {
        self.sizes[index].1.to_string()
    }

    pub fn height_c_str(&self, index: usize) -> CString {
        CString::from_str(&self.height_str(index)).unwrap()
    }

    pub fn set_height(&mut self, index: usize, height: &str) -> bool {
        match height.parse::<u16>() {
            Ok(value) => {
                self.sizes[index].1 = value;
                true
            }
            Err(_) => false,
        }
    }

    pub fn pos_x_str(&self, index: usize) -> String {
        self.pos[index].0.to_string()
    }

    pub fn pos_x_c_str(&self, index: usize) -> CString {
        CString::from_str(&self.pos_x_str(index)).unwrap()
    }

    pub fn set_pos_x(&mut self, index: usize, pos_x: &str) -> bool {
        match pos_x.parse::<u16>() {
            Ok(value) => {
                self.pos[index].0 = value;
                true
            }
            Err(_) => false,
        }
    }

    pub fn pos_y_str(&self, index: usize) -> String {
        self.pos[index].1.to_string()
    }

    pub fn pos_y_c_str(&self, index: usize) -> CString {
        CString::from_str(&self.pos_y_str(index)).unwrap()
    }

    pub fn set_pos_y(&mut self, index: usize, pos_y: &str) -> bool {
        match pos_y.parse::<u16>() {
            Ok(value) => {
                self.pos[index].1 = value;
                true
            }
            Err(_) => false,
        }
    }

    pub fn rot_str(&self, index: usize) -> String {
        self.rotation[index].to_string()
    }

    pub fn rot_c_str(&self, index: usize) -> CString {
        CString::from_str(&self.rot_str(index)).unwrap()
    }

    pub fn set_rot(&mut self, index: usize, rot: &str) -> bool {
        match rot.parse::<u16>() {
            Ok(value) => {
                self.rotation[index] = value;
                true
            }
            Err(_) => false,
        }
    }

    pub fn wide_screen_coefficient_str(&self) -> String {
        self.wide_screen_coefficient.to_string()
    }

    pub fn wide_screen_coefficient_c_str(&self) -> CString {
        CString::from_str(&self.wide_screen_coefficient_str()).unwrap()
    }

    pub fn set_wide_screen_coefficient(&mut self, wide_screen_coefficient: &str) -> bool {
        match wide_screen_coefficient.parse::<f32>() {
            Ok(value) => {
                self.wide_screen_coefficient = value;
                true
            }
            Err(_) => false,
        }
    }

    fn parse_ini_tuple(value: Option<&str>) -> (u16, u16) {
        match value {
            None => (0, 0),
            Some(value) => {
                let values: Vec<&str> = value.split(",").collect();
                if values.len() == 2 {
                    (values[0].parse::<u16>().unwrap_or(0), values[1].parse::<u16>().unwrap_or(0))
                } else {
                    (0, 0)
                }
            }
        }
    }

    pub fn from_ini(name: &str, props: &Properties) -> Self {
        CustomLayout {
            name: name.to_string(),
            sizes: [Self::parse_ini_tuple(props.get("sizes_top")), Self::parse_ini_tuple(props.get("sizes_bottom"))],
            pos: [Self::parse_ini_tuple(props.get("pos_top")), Self::parse_ini_tuple(props.get("pos_bottom"))],
            rotation: [
                props.get("rot_top").unwrap_or("0").parse::<u16>().unwrap_or(0),
                props.get("rot_bottom").unwrap_or("0").parse::<u16>().unwrap_or(0),
            ],
            wide_screen_coefficient: props.get("wide_screen_coefficient").unwrap_or("1.0").parse::<f32>().unwrap_or(1.0),
            overlay: props.get("overlay").filter(|s| !s.is_empty()).map(str::to_string),
        }
    }

    fn ini_tuple(value: (u16, u16)) -> String {
        format!("{},{}", value.0, value.1)
    }

    pub fn to_ini(&self, section_setter: &mut SectionSetter) {
        section_setter.set("sizes_top", Self::ini_tuple(self.sizes[0]));
        section_setter.set("sizes_bottom", Self::ini_tuple(self.sizes[1]));
        section_setter.set("pos_top", Self::ini_tuple(self.pos[0]));
        section_setter.set("pos_bottom", Self::ini_tuple(self.pos[1]));
        section_setter.set("rot_top", self.rotation[0].to_string());
        section_setter.set("rot_bottom", self.rotation[1].to_string());
        section_setter.set("wide_screen_coefficient", self.wide_screen_coefficient.to_string());
        section_setter.set("overlay", self.overlay.as_deref().unwrap_or(""));
    }
}

impl Default for CustomLayout {
    fn default() -> Self {
        CustomLayout {
            name: "".to_string(),
            sizes: [(DISPLAY_WIDTH as u16, DISPLAY_HEIGHT as u16); 2],
            pos: [(0, 0), (DISPLAY_WIDTH as u16, 0)],
            rotation: [0; 2],
            wide_screen_coefficient: 1.0,
            overlay: None,
        }
    }
}
