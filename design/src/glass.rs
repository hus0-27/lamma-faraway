//! Frosted glass over the film.
//!
//! egui has no backdrop blur, so we blur the film ourselves: each frame, after mpv renders
//! into its texture, [`GlassBlur::update`] makes a small blurred copy (dual Kawase, 1/4 size,
//! about 0.2 ms on an M1). Glass shapes then paint the matching part of that copy under a
//! dark tint, so the controls look like frosted glass while the film keeps playing.
//!
//! Where there is no film behind a control (top bar, lobby, settings) use `Backdrop::None`
//! and the opaque fallback tint is used instead.

use crate::tokens::{glass, radius};
use egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, TextureId, epaint::RectShape,
};
use glow::HasContext as _;
use std::sync::Arc;

thread_local! {
    /// Some glass over the film was painted since this was last asked.
    static SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Which tint a glass surface gets. See `tokens::glass` and the contrast tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassKind {
    /// Icon-only controls: dock buttons, room pill.
    Control,
    /// Surfaces that carry text: chat panel, toasts, menus over the film.
    Text,
}

/// What lies behind a glass surface.
#[derive(Clone, Copy, Debug)]
pub enum Backdrop {
    /// The blurred film. `video_rect` is where the film is painted on screen.
    Film {
        blurred: TextureId,
        video_rect: Rect,
    },
    /// Nothing to blur: use the solid fallback.
    None,
}

impl Backdrop {
    pub fn film(blur: &GlassBlur, video_rect: Rect) -> Self {
        match blur.texture_id {
            Some(blurred) if blur.has_frame => Backdrop::Film {
                blurred,
                video_rect,
            },
            _ => Backdrop::None,
        }
    }
}

/// Paints one glass surface: blurred film, tint, hairline, top highlight.
pub fn paint(
    painter: &Painter,
    rect: Rect,
    corner: CornerRadius,
    kind: GlassKind,
    backdrop: Backdrop,
) {
    paint_with_alpha(painter, rect, corner, kind, backdrop, 1.0)
}

/// Same as [`paint`], faded (for auto-hide and panel transitions).
pub fn paint_with_alpha(
    painter: &Painter,
    rect: Rect,
    corner: CornerRadius,
    kind: GlassKind,
    backdrop: Backdrop,
    alpha: f32,
) {
    if alpha <= 0.0 {
        return;
    }
    let fade = |c: Color32| c.gamma_multiply(alpha);
    let tint = match (kind, backdrop) {
        (_, Backdrop::None) => glass::FALLBACK,
        (GlassKind::Control, _) => glass::CONTROL,
        (GlassKind::Text, _) => glass::TEXT,
    };
    if let Backdrop::Film {
        blurred,
        video_rect,
    } = backdrop
    {
        SEEN.set(true);
        let size = video_rect.size();
        if size.x > 0.0 && size.y > 0.0 {
            let uv = Rect::from_min_max(
                Pos2::new(
                    (rect.min.x - video_rect.min.x) / size.x,
                    (rect.min.y - video_rect.min.y) / size.y,
                ),
                Pos2::new(
                    (rect.max.x - video_rect.min.x) / size.x,
                    (rect.max.y - video_rect.min.y) / size.y,
                ),
            );
            painter.add(
                RectShape::filled(rect, corner, fade(Color32::WHITE)).with_texture(blurred, uv),
            );
        }
    }
    painter.rect_filled(rect, corner, fade(tint));
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(1.0_f32, fade(glass::STROKE)),
        StrokeKind::Inside,
    );
    // Top highlight: a 1 px line inset by the corner radius.
    let r = corner.nw.max(corner.ne) as f32;
    let y = rect.top() + 1.0;
    if rect.width() > 2.0 * r + 2.0 {
        painter.line_segment(
            [
                Pos2::new(rect.left() + r, y),
                Pos2::new(rect.right() - r, y),
            ],
            Stroke::new(1.0_f32, fade(glass::HIGHLIGHT)),
        );
    }
}

/// A glass `egui::Frame` look-alike for solid areas (no film behind). Use for windows,
/// lobby cards and settings sections so they match the glass family.
pub fn solid_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(crate::tokens::color::NIGHT_2)
        .stroke(Stroke::new(1.0_f32, crate::tokens::color::LINE))
        .corner_radius(radius::PANEL)
        .inner_margin(egui::Margin::same(20))
}

struct Target {
    texture: glow::Texture,
    fbo: glow::Framebuffer,
    size: [i32; 2],
}

/// Blurs the film texture into a small texture egui can paint from.
///
/// ```ignore
/// // App::new
/// let blur = GlassBlur::new(cc.gl.clone().unwrap())?;
/// // first App::update (a Frame is needed to register native textures)
/// blur.texture_id = Some(frame.register_native_glow_texture(blur.output()));
/// // every frame, right after player.render(size):
/// blur.update(player.gl_texture(), size);
/// ```
pub struct GlassBlur {
    gl: Arc<glow::Context>,
    down: glow::Program,
    up: glow::Program,
    vao: glow::VertexArray,
    levels: Vec<Target>,
    out: Target,
    srgb: bool,
    /// Set after registering [`GlassBlur::output`] with eframe.
    pub texture_id: Option<TextureId>,
    has_frame: bool,
    /// The film moved on since it was last blurred.
    stale: bool,
}

const VERT: &str = r#"
out vec2 v_uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const DOWN: &str = r#"
in vec2 v_uv;
out vec4 frag;
uniform sampler2D u_tex;
uniform vec2 u_half_texel;
uniform float u_offset;
void main() {
    vec2 o = u_half_texel * u_offset;
    vec4 s = texture(u_tex, v_uv) * 4.0;
    s += texture(u_tex, v_uv - o);
    s += texture(u_tex, v_uv + o);
    s += texture(u_tex, v_uv + vec2(o.x, -o.y));
    s += texture(u_tex, v_uv - vec2(o.x, -o.y));
    frag = vec4((s / 8.0).rgb, 1.0);
}
"#;

const UP: &str = r#"
in vec2 v_uv;
out vec4 frag;
uniform sampler2D u_tex;
uniform vec2 u_half_texel;
uniform float u_offset;
uniform float u_saturation;
void main() {
    vec2 o = u_half_texel * u_offset;
    vec4 s = texture(u_tex, v_uv + vec2(-o.x * 2.0, 0.0));
    s += texture(u_tex, v_uv + vec2(-o.x, o.y)) * 2.0;
    s += texture(u_tex, v_uv + vec2(0.0, o.y * 2.0));
    s += texture(u_tex, v_uv + vec2(o.x, o.y)) * 2.0;
    s += texture(u_tex, v_uv + vec2(o.x * 2.0, 0.0));
    s += texture(u_tex, v_uv + vec2(o.x, -o.y)) * 2.0;
    s += texture(u_tex, v_uv + vec2(0.0, -o.y * 2.0));
    s += texture(u_tex, v_uv + vec2(-o.x, -o.y)) * 2.0;
    vec3 c = (s / 12.0).rgb;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    frag = vec4(max(mix(vec3(l), c, u_saturation), 0.0), 1.0);
}
"#;

impl GlassBlur {
    pub fn new(gl: Arc<glow::Context>) -> Result<Self, String> {
        unsafe {
            let version = egui_glow::ShaderVersion::get(&gl);
            if !version.is_new_shader_interface() {
                return Err(format!(
                    "glass blur needs GLSL 1.40 / ES 3.0, found {version:?}"
                ));
            }
            let header = format!(
                "{}{}",
                version.version_declaration(),
                if version.is_embedded() {
                    "precision mediump float;\n"
                } else {
                    ""
                }
            );
            let down = link(&gl, &header, DOWN)?;
            let up = link(&gl, &header, UP)?;
            let vao = gl.create_vertex_array()?;
            let srgb = !version.is_embedded();
            let mut levels = Vec::new();
            for _ in 0..glass::BLUR_LEVELS {
                levels.push(target(&gl, srgb)?);
            }
            let out = target(&gl, srgb)?;
            Ok(Self {
                gl,
                down,
                up,
                vao,
                levels,
                out,
                srgb,
                texture_id: None,
                has_frame: false,
                stale: true,
            })
        }
    }

    /// The texture to register once with `frame.register_native_glow_texture`.
    /// It keeps the same handle when the window resizes.
    pub fn output(&self) -> glow::Texture {
        self.out.texture
    }

    /// True once at least one frame has been blurred.
    pub fn has_frame(&self) -> bool {
        self.has_frame
    }

    /// Like [`GlassBlur::update`], but only when it shows: the film has a new picture
    /// (`changed`) and glass is on the screen. With the controls hidden, nothing is blurred.
    /// Glass that has just appeared gets its fresh blur on the very next frame, while it is
    /// still fading in. Returns whether it blurred.
    pub fn update_if_seen(&mut self, src: glow::Texture, src_size: [i32; 2], changed: bool) -> bool {
        self.stale |= changed;
        let seen = SEEN.replace(false);
        if !(self.stale && seen) && self.has_frame {
            return false;
        }
        self.update(src, src_size);
        self.stale = false;
        true
    }

    /// Blur `src` (the film texture, `src_size` pixels). Call once per frame after mpv renders.
    pub fn update(&mut self, src: glow::Texture, src_size: [i32; 2]) {
        if src_size[0] < 8 || src_size[1] < 8 {
            return;
        }
        let gl = self.gl.clone();
        unsafe {
            // Sizes: level i is 1/2^(i+1) of the film; output is the same size as level 1 (1/4).
            let mut sizes = Vec::new();
            for i in 0..self.levels.len() {
                let d = 1 << (i + 1);
                sizes.push([(src_size[0] / d).max(1), (src_size[1] / d).max(1)]);
            }
            for (t, s) in self.levels.iter_mut().zip(&sizes) {
                resize(&gl, t, *s, self.srgb);
            }
            let out_size = sizes.get(1).copied().unwrap_or(sizes[0]);
            resize(&gl, &mut self.out, out_size, self.srgb);

            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            if self.srgb {
                gl.enable(glow::FRAMEBUFFER_SRGB);
            }
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);

            // Down: film → L0 → L1 → L2 …
            gl.use_program(Some(self.down));
            set_common(&gl, self.down, glass::BLUR_OFFSET);
            let mut from = (src, src_size);
            for t in &self.levels {
                pass(&gl, self.down, from, t);
                from = (t.texture, t.size);
            }
            // Up: last level → … → output (1/4 size).
            gl.use_program(Some(self.up));
            set_common(&gl, self.up, glass::BLUR_OFFSET);
            let sat = gl.get_uniform_location(self.up, "u_saturation");
            gl.uniform_1_f32(sat.as_ref(), 1.0);
            // Up: last level → … → output (output is the size of level 1, i.e. 1/4 of the film).
            let n = self.levels.len();
            let mut i = n - 1;
            loop {
                let final_step = i <= 1;
                if final_step {
                    gl.uniform_1_f32(sat.as_ref(), glass::SATURATION);
                }
                let src_t = (self.levels[i].texture, self.levels[i].size);
                let dst = if final_step {
                    &self.out
                } else {
                    &self.levels[i - 1]
                };
                pass(&gl, self.up, src_t, dst);
                if final_step {
                    break;
                }
                i -= 1;
            }

            // Leave GL as egui expects it.
            if self.srgb {
                gl.disable(glow::FRAMEBUFFER_SRGB);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            self.has_frame = true;
        }
    }

    /// Frees GL objects. Call from `App::on_exit`.
    pub fn destroy(&self) {
        unsafe {
            let gl = &self.gl;
            gl.delete_program(self.down);
            gl.delete_program(self.up);
            gl.delete_vertex_array(self.vao);
            for t in self.levels.iter().chain(std::iter::once(&self.out)) {
                gl.delete_framebuffer(t.fbo);
                gl.delete_texture(t.texture);
            }
        }
    }
}

unsafe fn link(gl: &glow::Context, header: &str, frag: &str) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        let mut shaders = Vec::new();
        for (kind, src) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, frag)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, &format!("{header}{src}"));
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(gl.get_shader_info_log(s));
            }
            gl.attach_shader(program, s);
            shaders.push(s);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        for s in shaders {
            gl.detach_shader(program, s);
            gl.delete_shader(s);
        }
        Ok(program)
    }
}

unsafe fn target(gl: &glow::Context, srgb: bool) -> Result<Target, String> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        let fbo = gl.create_framebuffer()?;
        let mut t = Target {
            texture,
            fbo,
            size: [0, 0],
        };
        resize(gl, &mut t, [4, 4], srgb);
        Ok(t)
    }
}

unsafe fn resize(gl: &glow::Context, t: &mut Target, size: [i32; 2], srgb: bool) {
    if t.size == size {
        return;
    }
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(t.texture));
        let internal = if srgb {
            glow::SRGB8_ALPHA8
        } else {
            glow::RGBA8
        };
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            internal as i32,
            size[0],
            size[1],
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(t.texture),
            0,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    }
    t.size = size;
}

unsafe fn set_common(gl: &glow::Context, program: glow::Program, offset: f32) {
    unsafe {
        let tex = gl.get_uniform_location(program, "u_tex");
        gl.uniform_1_i32(tex.as_ref(), 0);
        let off = gl.get_uniform_location(program, "u_offset");
        gl.uniform_1_f32(off.as_ref(), offset);
    }
}

unsafe fn pass(
    gl: &glow::Context,
    program: glow::Program,
    from: (glow::Texture, [i32; 2]),
    to: &Target,
) {
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(to.fbo));
        gl.viewport(0, 0, to.size[0], to.size[1]);
        gl.bind_texture(glow::TEXTURE_2D, Some(from.0));
        let ht = gl.get_uniform_location(program, "u_half_texel");
        gl.uniform_2_f32(ht.as_ref(), 0.5 / from.1[0] as f32, 0.5 / from.1[1] as f32);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
    }
}
