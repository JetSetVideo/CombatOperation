//! True render scale (wave 6): the 3-D camera draws into its own image at `scale` x the window's LOGICAL size, a 2-D camera
//! shows it stretched over the window, and HUD and lettering stay at the display's native size. `CO_RENDER_SCALE=1.25 | 1.5 |
//! 2.0 | native`; unset = [`DEFAULT_SCALE`] on dense displays (gate 6.1: every level inside 11 / 16.6 ms, native misses it on 8 of 12). `main.rs` must not touch the window's scale factor.
use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::math::FloatOrd;
use bevy::render::camera::{ImageRenderTarget, RenderTarget};
use bevy::window::PrimaryWindow;

/// The image the 3-D camera draws to.
#[derive(Resource)]
pub struct ScaledTarget {
    image: Handle<Image>,
    scale: f32,
}

/// Judged side by side against native at gate 6.1.
pub const DEFAULT_SCALE: f32 = 1.5;

/// `None` = draw straight to the window. `value` is `CO_RENDER_SCALE`, `display` the window's own scale factor: a display
/// that is not denser than the default would only cost more, so it stays native.
pub fn choose(value: Option<&str>, display: f32) -> Option<f32> {
    match value.map(str::trim) {
        Some("native") => None,
        Some(v) if v.parse::<f32>().is_ok_and(|s| s > 0.0) => v.parse::<f32>().ok().map(|s| s.clamp(0.5, 3.0)),
        _ => (display > DEFAULT_SCALE).then_some(DEFAULT_SCALE),
    }
}

/// Pixels of the 3-D image for a window of `logical` size.
pub fn target_px(logical: Vec2, scale: f32) -> UVec2 {
    (logical * scale).round().as_uvec2().max(UVec2::ONE)
}

pub fn redirect_camera(
    mut commands: Commands,
    mut cams: Query<&mut Camera, Added<MainCamera>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    mut tel: ResMut<Telemetry>,
) {
    let (Ok(mut cam), Ok(win)) = (cams.single_mut(), windows.single()) else { return };
    let Some(scale) = choose(std::env::var("CO_RENDER_SCALE").ok().as_deref(), win.scale_factor()) else { return };
    let px = target_px(win.size(), scale);
    let size = Extent3d { width: px.x, height: px.y, depth_or_array_layers: 1 };
    let mut img = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::bevy_default(), RenderAssetUsages::default());
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let image = images.add(img);
    // the scale factor keeps `logical_viewport_size` and `world_to_viewport` in the window's own units
    cam.target = RenderTarget::Image(ImageRenderTarget { handle: image.clone(), scale_factor: FloatOrd(scale) });
    let screen = commands.spawn((Camera2d, Camera { order: 10, ..default() }, Msaa::Off, IsDefaultUiCamera, Name::new("ScreenCamera"))).id();
    commands.spawn((
        ImageNode::new(image.clone()),
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        GlobalZIndex(i32::MIN),
        UiTargetCamera(screen),
        bevy::ui::FocusPolicy::Pass,
        Name::new("ScaledScene"),
    ));
    tel.set("render.scale", scale as f64);
    tel.set("render.scale_w", px.x as f64);
    commands.insert_resource(ScaledTarget { image, scale });
}

/// The window changed size: so does the image.
pub fn follow_window(target: Option<Res<ScaledTarget>>, windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>, mut images: ResMut<Assets<Image>>) {
    let (Some(t), Ok(win)) = (target, windows.single()) else { return };
    let px = target_px(win.size(), t.scale);
    if images.get(&t.image).is_some_and(|i| i.size() != px) {
        if let Some(i) = images.get_mut(&t.image) {
            i.resize(Extent3d { width: px.x, height: px.y, depth_or_array_layers: 1 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scale_has_its_own_pixels() {
        let l = Vec2::new(1600.0, 900.0);
        assert_eq!([1.0, 1.25, 1.5, 2.0].map(|s| target_px(l, s)), [UVec2::new(1600, 900), UVec2::new(2000, 1125), UVec2::new(2400, 1350), UVec2::new(3200, 1800)]);
    }

    #[test]
    fn default_only_on_dense_displays() {
        assert_eq!(choose(None, 2.0), Some(1.5));
        assert_eq!(choose(None, 1.0), None, "an ordinary monitor stays native");
        assert_eq!(choose(Some("native"), 2.0), None);
        assert_eq!(choose(Some("1.25"), 1.0), Some(1.25));
        assert_eq!(choose(Some("nonsense"), 2.0), Some(1.5));
    }
}
