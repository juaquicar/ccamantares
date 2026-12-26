//! Motor WebGL2: cielo, suelo, calles con tráfico, ciudad, haces, arcos y resplandor.
use crate::camara::{rampa, Camara, FOV, M4};
use crate::malla::Malla;
use crate::sombreadores as gl_src;
use crate::tema::{lineal, Tema};
use antares_nucleo::binario::{LADO, PASO};
use js_sys::{Float32Array, Uint32Array, Uint8Array};
use std::cell::RefCell;
use std::collections::HashMap;
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer,
    WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

struct Programa {
    p: WebGlProgram,
    u: RefCell<HashMap<&'static str, Option<WebGlUniformLocation>>>,
}

pub struct Bloque {
    pub ox: f64,
    pub oy: f64,
    paso: f32,
    alto: f32,
    lado: f64,
    v_pared: WebGlVertexArrayObject,
    v_tejado: WebGlVertexArrayObject,
    v_via: WebGlVertexArrayObject,
    v_suelo: WebGlVertexArrayObject,
    buffers: Vec<WebGlBuffer>,
    cortes: Vec<(u32, u32)>,
    n_vias: i32,
    n_suelo: i32,
    pub nacida: f64,
}

/// Un haz: posición relativa a la cámara, altura, color, opacidad, tamaño y fase. Diez números por instancia.
#[derive(Default)]
pub struct Escena {
    pub haces: Vec<f32>,
    pub ondas: Vec<f32>,
    pub arcos: Vec<f32>,
    pub apagado: f32,
    /// Grupos + 1 → color e intensidad (512 × RGBA).
    pub grupos: Vec<u8>,
}

struct Lienzo {
    fb: WebGlFramebuffer,
    tex: WebGlTexture,
    w: i32,
    h: i32,
}

pub struct Motor {
    gl: Gl,
    pub canvas: HtmlCanvasElement,
    p: HashMap<&'static str, Programa>,
    vacio: WebGlVertexArrayObject,
    din: WebGlVertexArrayObject,
    b_din: WebGlBuffer,
    v_mar: WebGlVertexArrayObject,
    tex_grupos: WebGlTexture,
    sombra: (WebGlFramebuffer, WebGlTexture),
    ms: Option<(WebGlFramebuffer, WebGlRenderbuffer, WebGlRenderbuffer)>,
    escena: Option<Lienzo>,
    cadena: Vec<Lienzo>,
    hdr: bool,
    pub muestras: i32,
    pub sombras: bool,
    /// Resolución interna respecto a píxeles CSS.
    pub escala: f64,
    /// Fracción de edificios lejanos que se dibuja.
    pub detalle: f64,
    pub bloques: HashMap<(i32, i32), Bloque>,
    pub metro: Option<Bloque>,
    pub iberia: Option<Bloque>,
    pub colmena: Option<Bloque>,
}

type R<T> = Result<T, String>;

impl Motor {
    pub fn nuevo(canvas: HtmlCanvasElement, gl: Gl, tactil: bool) -> R<Motor> {
        let hdr = gl.get_extension("EXT_color_buffer_float").ok().flatten().is_some();
        let _ = gl.get_extension("OES_texture_float_linear");
        let mut p = HashMap::new();
        let f = |v: &str, x: &str| [v.to_string(), x.to_string()];
        for (n, s) in [
            ("cielo", gl_src::cielo()), ("suelo", gl_src::suelo()), ("via", gl_src::via()), ("pared", gl_src::pared()),
            ("tejado", gl_src::tejado()), ("pared_s", gl_src::pared_sombra()), ("tejado_s", gl_src::tejado_sombra()),
            ("haz", gl_src::haz()), ("arco", gl_src::arco()), ("baja", f(gl_src::PLENA_V, gl_src::BAJA_F)),
            ("sube", f(gl_src::PLENA_V, gl_src::SUBE_F)), ("final", f(gl_src::PLENA_V, gl_src::FINAL_F)),
        ] {
            p.insert(n, compila(&gl, &s[0], &s[1]).map_err(|e| format!("{n}: {e}"))?);
        }
        let vao = || gl.create_vertex_array().ok_or("vao".to_string());
        let (vacio, din, v_mar) = (vao()?, vao()?, vao()?);
        let b_din = gl.create_buffer().ok_or("buffer")?;
        gl.bind_vertex_array(Some(&din));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&b_din));
        for (i, (n, o)) in [(4, 0), (4, 16), (2, 32)].into_iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_with_i32(i as u32, n, Gl::FLOAT, false, 40, o);
            gl.vertex_attrib_divisor(i as u32, 1);
        }
        // El mar: un rectángulo enorme bajo todo lo demás.
        gl.bind_vertex_array(Some(&v_mar));
        let b = gl.create_buffer().ok_or("buffer")?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&b));
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &Float32Array::from(&[-1.0f32, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0][..]), Gl::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, 8, 0);

        let tex_grupos = textura(&gl, Gl::NEAREST)?;
        let ts = gl.create_texture().ok_or("textura")?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&ts));
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::DEPTH_COMPONENT24, 2048, 2048);
        for (k, v) in [(Gl::TEXTURE_MIN_FILTER, Gl::LINEAR), (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR), (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE), (Gl::TEXTURE_COMPARE_MODE, Gl::COMPARE_REF_TO_TEXTURE), (Gl::TEXTURE_COMPARE_FUNC, Gl::LEQUAL)] {
            gl.tex_parameteri(Gl::TEXTURE_2D, k, v as i32);
        }
        let fs = gl.create_framebuffer().ok_or("fb")?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fs));
        gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::TEXTURE_2D, Some(&ts), 0);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        Ok(Motor {
            canvas, p, vacio, din, b_din, v_mar, tex_grupos, sombra: (fs, ts), ms: None, escena: None, cadena: vec![], hdr,
            muestras: if tactil { 2 } else { 4 }, sombras: !tactil, escala: 1.0, detalle: if tactil { 0.6 } else { 1.0 },
            bloques: HashMap::new(), metro: None, iberia: None, colmena: None, gl,
        })
    }

    fn usa(&self, n: &str) -> &Programa {
        let p = &self.p[n];
        self.gl.use_program(Some(&p.p));
        p
    }
    fn u(&self, p: &Programa, n: &'static str) -> Option<WebGlUniformLocation> {
        p.u.borrow_mut().entry(n).or_insert_with(|| self.gl.get_uniform_location(&p.p, n)).clone()
    }
    fn f1(&self, p: &Programa, n: &'static str, v: f32) {
        self.gl.uniform1f(self.u(p, n).as_ref(), v);
    }
    fn i1(&self, p: &Programa, n: &'static str, v: i32) {
        self.gl.uniform1i(self.u(p, n).as_ref(), v);
    }
    fn f2(&self, p: &Programa, n: &'static str, a: f32, b: f32) {
        self.gl.uniform2f(self.u(p, n).as_ref(), a, b);
    }
    fn f3(&self, p: &Programa, n: &'static str, v: [f32; 3]) {
        self.gl.uniform3f(self.u(p, n).as_ref(), v[0], v[1], v[2]);
    }
    fn m4(&self, p: &Programa, n: &'static str, m: &M4) {
        self.gl.uniform_matrix4fv_with_f32_array(self.u(p, n).as_ref(), false, m);
    }

    #[allow(clippy::too_many_arguments)]
    /// Sube una malla. `alto` es la cota máxima en metros, para descartar lo que no se ve.
    pub fn subir(&self, m: &Malla, ox: f64, oy: f64, paso: f64, lado: f64, alto: f32, ahora: f64) -> R<Bloque> {
        let gl = &self.gl;
        let mut buffers = Vec::new();
        let mut nuevo = |d: &[u8]| -> R<()> {
            let b = gl.create_buffer().ok_or("buffer")?;
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&b));
            // Copia de JS: la memoria de WebAssembly puede moverse.
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &Uint8Array::from(d), Gl::STATIC_DRAW);
            buffers.push(b);
            Ok(())
        };
        // Atributos: (lugar, componentes, tipo, desplazamiento)
        type A = (u32, i32, u32, i32);
        let vao = |l: &[A], paso: i32, div: u32| -> R<WebGlVertexArrayObject> {
            let v = gl.create_vertex_array().ok_or("vao")?;
            gl.bind_vertex_array(Some(&v));
            for &(i, n, t, o) in l {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_with_i32(i, n, t, false, paso, o);
                gl.vertex_attrib_divisor(i, div);
            }
            Ok(v)
        };
        gl.bind_vertex_array(None);
        nuevo(&m.paredes)?;
        let v_pared = vao(&[(0, 4, Gl::SHORT, 0), (1, 2, Gl::UNSIGNED_SHORT, 8), (2, 1, Gl::UNSIGNED_SHORT, 12), (3, 1, Gl::UNSIGNED_BYTE, 14)], 16, 1)?;
        gl.bind_vertex_array(None);
        nuevo(&m.tejados)?;
        let v_tejado = vao(&[(0, 2, Gl::SHORT, 0), (1, 1, Gl::UNSIGNED_SHORT, 4), (2, 1, Gl::UNSIGNED_SHORT, 6), (3, 1, Gl::UNSIGNED_BYTE, 8)], 12, 0)?;
        let indices = |d: &[u32]| -> R<WebGlBuffer> {
            let b = gl.create_buffer().ok_or("buffer")?;
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&b));
            gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &Uint32Array::from(d), Gl::STATIC_DRAW);
            Ok(b)
        };
        let i1 = indices(&m.indices)?;
        gl.bind_vertex_array(None);
        nuevo(&m.vias)?;
        let v_via = vao(&[(0, 4, Gl::SHORT, 0), (1, 1, Gl::UNSIGNED_SHORT, 8), (2, 2, Gl::UNSIGNED_BYTE, 10)], 12, 1)?;
        gl.bind_vertex_array(None);
        nuevo(&m.suelo)?;
        let v_suelo = vao(&[(0, 2, Gl::SHORT, 0), (1, 1, Gl::UNSIGNED_BYTE, 4)], 8, 0)?;
        let i2 = indices(&m.i_suelo)?;
        gl.bind_vertex_array(None);
        buffers.extend([i1, i2]);
        Ok(Bloque {
            ox, oy, paso: paso as f32, alto, lado, v_pared, v_tejado, v_via, v_suelo, buffers, cortes: m.cortes.clone(),
            n_vias: m.n_vias as i32, n_suelo: m.i_suelo.len() as i32, nacida: ahora,
        })
    }

    pub fn soltar(&self, b: Bloque) {
        for v in [&b.v_pared, &b.v_tejado, &b.v_via, &b.v_suelo] {
            self.gl.delete_vertex_array(Some(v));
        }
        b.buffers.iter().for_each(|x| self.gl.delete_buffer(Some(x)));
    }

    fn lienzo(&self, w: i32, h: i32) -> R<Lienzo> {
        let gl = &self.gl;
        let tex = gl.create_texture().ok_or("textura")?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&tex));
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, if self.hdr { Gl::RGBA16F } else { Gl::RGBA8 }, w, h);
        for (k, v) in [(Gl::TEXTURE_MIN_FILTER, Gl::LINEAR), (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR), (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE), (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE)] {
            gl.tex_parameteri(Gl::TEXTURE_2D, k, v as i32);
        }
        let fb = gl.create_framebuffer().ok_or("fb")?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fb));
        gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, Gl::TEXTURE_2D, Some(&tex), 0);
        Ok(Lienzo { fb, tex, w, h })
    }

    fn prepara_lienzos(&mut self, w: i32, h: i32) -> R<()> {
        if self.escena.as_ref().is_some_and(|e| e.w == w && e.h == h) {
            return Ok(());
        }
        let gl = self.gl.clone();
        for l in self.escena.take().into_iter().chain(self.cadena.drain(..)) {
            gl.delete_framebuffer(Some(&l.fb));
            gl.delete_texture(Some(&l.tex));
        }
        if let Some((f, a, b)) = self.ms.take() {
            gl.delete_framebuffer(Some(&f));
            gl.delete_renderbuffer(Some(&a));
            gl.delete_renderbuffer(Some(&b));
        }
        self.canvas.set_width(w as u32);
        self.canvas.set_height(h as u32);
        self.escena = Some(self.lienzo(w, h)?);
        let (mut a, mut b) = (w / 2, h / 2);
        while self.cadena.len() < 6 && a.min(b) > 8 {
            let l = self.lienzo(a, b)?;
            self.cadena.push(l);
            (a, b) = (a / 2, b / 2);
        }
        let fb = gl.create_framebuffer().ok_or("fb")?;
        let (c, z) = (gl.create_renderbuffer().ok_or("rb")?, gl.create_renderbuffer().ok_or("rb")?);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fb));
        // En pantallas muy densas bastan dos muestras y ahorran cientos de megas.
        let muestras = if w * h > 4_500_000 { self.muestras.min(2) } else { self.muestras };
        for (r, f, p) in [(&c, if self.hdr { Gl::RGBA16F } else { Gl::RGBA8 }, Gl::COLOR_ATTACHMENT0), (&z, Gl::DEPTH_COMPONENT24, Gl::DEPTH_ATTACHMENT)] {
            gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(r));
            gl.renderbuffer_storage_multisample(Gl::RENDERBUFFER, muestras, f, w, h);
            gl.framebuffer_renderbuffer(Gl::FRAMEBUFFER, p, Gl::RENDERBUFFER, Some(r));
        }
        if gl.check_framebuffer_status(Gl::FRAMEBUFFER) != Gl::FRAMEBUFFER_COMPLETE {
            if !self.hdr {
                return Err("la tarjeta gráfica no admite el lienzo".into());
            }
            self.hdr = false;
            self.escena.as_mut().unwrap().w = 0;
            self.ms = Some((fb, c, z));
            return self.prepara_lienzos(w, h);
        }
        self.ms = Some((fb, c, z));
        Ok(())
    }

    fn visible(&self, b: &Bloque, cam: &Camara, m: &M4) -> bool {
        // Las ocho esquinas de la caja fuera del mismo plano → no se ve.
        let mut fuera = [true; 5];
        for i in 0..8 {
            let p = crate::camara::aplica(m, [
                (b.ox - cam.x + if i & 1 > 0 { b.lado + 120.0 } else { -120.0 }) as f32,
                (b.oy - cam.y + if i & 2 > 0 { b.lado + 120.0 } else { -120.0 }) as f32,
                if i & 4 > 0 { b.alto } else { 0.0 },
            ]);
            for (k, f) in [p[0] < -p[3], p[0] > p[3], p[1] < -p[3], p[1] > p[3], p[3] < 0.0].into_iter().enumerate() {
                fuera[k] &= f;
            }
        }
        !fuera.contains(&true)
    }

    pub fn pintar(&mut self, cam: &Camara, tema: Tema, t: f64, ahora: f64, esc: &Escena) -> R<()> {
        // La caja exacta, con decimales: con zoom del navegador no mide un número entero de píxeles CSS.
        let caja = self.canvas.get_bounding_client_rect();
        let (cw, ch) = (caja.width().max(1.0), caja.height().max(1.0));
        let (w, h) = (((cw * self.escala).round() as i32).max(16), ((ch * self.escala).round() as i32).max(16));
        self.prepara_lienzos(w, h)?;
        let gl = &self.gl;
        let aspecto = w as f64 / h as f64;
        let vp = cam.matriz(aspecto);
        let luz = tema.luz();
        let ojo = cam.ojo();
        let ejes = cam.ejes().map(|e| e.map(|v| v as f32));
        let ls = {
            let l = luz.sol;
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            l.map(|x| x / n)
        };
        let sombras = self.sombras && luz.noche < 0.9 && cam.dist < 7000.0;
        let vps = matriz_sombra(ls, (cam.dist * 1.15).max(260.0) as f32);
        let seg = (t / 1000.0) as f32;
        let comunes = |p: &Programa, vp: &M4| {
            self.m4(p, "u_vp", vp);
            self.f3(p, "u_ojo", ojo.map(|v| v as f32));
            self.f1(p, "u_t", seg);
            self.f1(p, "u_niebla", (cam.dist * 7.5 + 5200.0) as f32);
            self.f1(p, "u_noche", luz.noche);
            self.f3(p, "u_sol", ls);
            self.f2(p, "u_pantalla", w as f32, h as f32);
            // Metros por píxel CSS a un metro de la cámara.
            self.f1(p, "u_px", (2.0 * (FOV / 2.0).tan() / ch) as f32);
            for (n, c) in luz.colores {
                let k = match n {
                    "u_c_sol" => luz.fuerza,
                    "u_c_amb" => luz.ambiente,
                    _ => 1.0,
                };
                self.f3(p, n, lineal(c).map(|v| v * k));
            }
            self.f3(p, "u_der", ejes[0]);
            self.f3(p, "u_arr", ejes[1]);
            self.i1(p, "u_grupos", 1);
            self.i1(p, "u_sombra", 2);
            self.m4(p, "u_vps", &vps);
            self.f1(p, "u_con_sombra", if sombras { 1.0 } else { 0.0 });
            self.f1(p, "u_dia", 1.0 - luz.noche.ceil());
            self.f1(p, "u_apagado", esc.apagado);
            self.f1(p, "u_trafico", luz.trafico * if cam.dist < 40_000.0 { 1.0 - 0.75 * rampa(cam.dist, 1200.0, 5000.0) as f32 } else { 0.0 });
            self.f1(p, "u_fino", cam.fino() as f32);
        };
        let rel = |b: &Bloque| [(b.ox - cam.x) as f32, (b.oy - cam.y) as f32, 0.0];

        // Teselas a la vista, de cerca a lejos, con cuánto detalle merece cada una.
        let mut vis: Vec<(&Bloque, f64)> = if cam.dist < 90_000.0 {
            self.bloques.values().filter(|b| self.visible(b, cam, &vp)).map(|b| {
                let d = (b.ox + b.lado / 2.0 - cam.x - ojo[0]).hypot(b.oy + b.lado / 2.0 - cam.y - ojo[1]).hypot(ojo[2]);
                (b, d)
            }).collect()
        } else {
            vec![]
        };
        vis.sort_by(|a, b| a.1.total_cmp(&b.1));
        let corte = |b: &Bloque, d: f64| -> (i32, i32) {
            if b.cortes.is_empty() {
                return (0, 0);
            }
            let f = (5500.0 * self.detalle / d).powf(1.15).clamp(0.05, 1.0);
            let k = ((b.cortes.len() as f64 * f) as usize).clamp(1, b.cortes.len());
            (b.cortes[k - 1].0 as i32, b.cortes[k - 1].1 as i32)
        };
        let ciudad = |pp: &str, pt: &str, vp: &M4| {
            for (n, es_pared) in [(pp, true), (pt, false)] {
                let p = self.usa(n);
                comunes(p, vp);
                self.f1(p, "u_ventanas", if cam.dist < 30_000.0 { 1.0 } else { 0.0 });
                self.f1(p, "u_g0", 0.0);
                for (b, d) in &vis {
                    let (np, ni) = corte(b, *d);
                    self.f3(p, "u_o", rel(b));
                    self.f1(p, "u_paso", b.paso);
                    self.f1(p, "u_edad", ((ahora - b.nacida) / 1100.0) as f32);
                    if es_pared {
                        gl.bind_vertex_array(Some(&b.v_pared));
                        gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, np);
                    } else {
                        gl.bind_vertex_array(Some(&b.v_tejado));
                        gl.draw_elements_with_i32(Gl::TRIANGLES, ni, Gl::UNSIGNED_INT, 0);
                    }
                }
            }
        };

        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.tex_grupos));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(Gl::TEXTURE_2D, 0, Gl::RGBA8 as i32, 512, 1, 0, Gl::RGBA, Gl::UNSIGNED_BYTE, Some(&esc.grupos)).map_err(|_| "grupos")?;
        gl.enable(Gl::CULL_FACE);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_mask(true);
        gl.disable(Gl::BLEND);
        gl.active_texture(Gl::TEXTURE2);
        if sombras {
            gl.bind_texture(Gl::TEXTURE_2D, None);
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.sombra.0));
            gl.viewport(0, 0, 2048, 2048);
            gl.clear(Gl::DEPTH_BUFFER_BIT);
            gl.enable(Gl::POLYGON_OFFSET_FILL);
            gl.polygon_offset(2.0, 3.0);
            ciudad("pared_s", "tejado_s", &vps);
            gl.disable(Gl::POLYGON_OFFSET_FILL);
        }
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.sombra.1));

        let ms = self.ms.as_ref().ok_or("lienzo")?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&ms.0));
        gl.viewport(0, 0, w, h);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        gl.disable(Gl::CULL_FACE);
        gl.disable(Gl::DEPTH_TEST);
        gl.depth_mask(false);

        let p = self.usa("cielo");
        comunes(p, &vp);
        self.f3(p, "u_del", ejes[2]);
        let tf = (FOV / 2.0).tan();
        self.f2(p, "u_tan", (tf * aspecto) as f32, tf as f32);
        self.f2(p, "u_desp", cam.dx as f32, cam.dy as f32);
        gl.bind_vertex_array(Some(&self.vacio));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        // Suelo, en orden de pintor.
        let p = self.usa("suelo");
        comunes(p, &vp);
        self.f2(p, "u_org", (cam.x % 1_048_576.0) as f32, (cam.y % 1_048_576.0) as f32);
        self.f1(p, "u_base", 20.0);
        self.f1(p, "u_paso", (cam.dist * 30.0 + 20_000.0) as f32);
        self.f3(p, "u_o", [0.0; 3]);
        gl.bind_vertex_array(Some(&self.v_mar));
        gl.vertex_attrib1f(1, 0.0);
        gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
        let suelo = |b: &Bloque, base: f32| {
            if b.n_suelo > 0 {
                self.f1(p, "u_base", base);
                self.f1(p, "u_paso", b.paso);
                self.f3(p, "u_o", rel(b));
                gl.bind_vertex_array(Some(&b.v_suelo));
                gl.draw_elements_with_i32(Gl::TRIANGLES, b.n_suelo, Gl::UNSIGNED_INT, 0);
            }
        };
        let cerca = cam.dist < 260_000.0;
        self.iberia.iter().for_each(|b| suelo(b, 10.0));
        if cerca {
            self.metro.iter().for_each(|b| suelo(b, 0.0));
        }
        vis.iter().for_each(|b| suelo(b.0, 0.0));

        gl.enable(Gl::BLEND);
        gl.blend_func_separate(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA, Gl::ONE, Gl::ONE);
        let p = self.usa("via");
        comunes(p, &vp);
        let via = |b: &Bloque, ancho: f32, alfa: f32| {
            if b.n_vias > 0 && alfa > 0.01 {
                self.f1(p, "u_ancho", ancho);
                self.f1(p, "u_alfa", alfa);
                self.f1(p, "u_min", 1.0);
                self.f1(p, "u_paso", b.paso);
                self.f3(p, "u_o", rel(b));
                gl.bind_vertex_array(Some(&b.v_via));
                gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, b.n_vias);
            }
        };
        if let Some(b) = &self.iberia {
            self.f3(p, "u_c_via", lineal(luz.colores[17].1));
            via(b, 0.65, ((cam.dist - 25_000.0) / 150_000.0).clamp(0.0, 0.6) as f32);
            self.f3(p, "u_c_via", lineal(luz.colores[10].1));
        }
        for b in vis.iter().filter(|b| b.1 < 14_000.0) {
            via(b.0, 0.0, 0.9);
        }
        if cerca {
            self.metro.iter().for_each(|b| via(b, 0.0, (1.4 - cam.dist as f32 / 180_000.0).clamp(0.0, 1.0)));
        }

        gl.disable(Gl::BLEND);
        gl.enable(Gl::CULL_FACE);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_mask(true);
        ciudad("pared", "tejado", &vp);
        if let Some(b) = &self.colmena {
            for (n, es_pared) in [("pared", true), ("tejado", false)] {
                let p = self.usa(n);
                comunes(p, &vp);
                self.f1(p, "u_apagado", 0.0);
                self.f1(p, "u_ventanas", 0.0);
                self.f1(p, "u_g0", 400.0);
                self.f3(p, "u_o", rel(b));
                self.f1(p, "u_paso", b.paso);
                self.f1(p, "u_edad", ((ahora - b.nacida) / 1100.0) as f32);
                let (np, ni) = b.cortes.last().copied().unwrap_or_default();
                if es_pared {
                    gl.bind_vertex_array(Some(&b.v_pared));
                    gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, np as i32);
                } else {
                    gl.bind_vertex_array(Some(&b.v_tejado));
                    gl.draw_elements_with_i32(Gl::TRIANGLES, ni as i32, Gl::UNSIGNED_INT, 0);
                }
            }
        }

        // Luz: se suma de noche, se mezcla de día (alfa premultiplicado sirve para las dos).
        gl.disable(Gl::CULL_FACE);
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.bind_vertex_array(Some(&self.din));
        let sube = |d: &[f32]| {
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.b_din));
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &Float32Array::from(d), Gl::DYNAMIC_DRAW);
            (d.len() / 10) as i32
        };
        if !esc.arcos.is_empty() {
            let p = self.usa("arco");
            comunes(p, &vp);
            let n = sube(&esc.arcos);
            gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 82, n);
        }
        let p = self.usa("haz");
        comunes(p, &vp);
        if !esc.ondas.is_empty() {
            self.i1(p, "u_tipo", 2);
            let n = sube(&esc.ondas);
            gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, n);
        }
        if !esc.haces.is_empty() {
            let n = sube(&esc.haces);
            for k in [0, 1] {
                self.i1(p, "u_tipo", k);
                // De cerca, ningún edificio tapa las bolas.
                if k == 1 && cam.fino() > 0.5 {
                    gl.disable(Gl::DEPTH_TEST);
                }
                gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, n);
            }
        }
        gl.disable(Gl::BLEND);
        gl.disable(Gl::DEPTH_TEST);

        let e = self.escena.as_ref().ok_or("lienzo")?;
        gl.bind_framebuffer(Gl::READ_FRAMEBUFFER, Some(&ms.0));
        gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, Some(&e.fb));
        gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, Gl::COLOR_BUFFER_BIT, Gl::NEAREST);

        gl.bind_vertex_array(Some(&self.vacio));
        gl.active_texture(Gl::TEXTURE0);
        let p = self.usa("baja");
        let mut src = e;
        for (i, l) in self.cadena.iter().enumerate() {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&l.fb));
            gl.viewport(0, 0, l.w, l.h);
            gl.bind_texture(Gl::TEXTURE_2D, Some(&src.tex));
            self.i1(p, "u_a", 0);
            self.f2(p, "u_e", 0.75 / src.w as f32 * 1.4, 0.75 / src.h as f32 * 1.4);
            self.f1(p, "u_umbral", if i == 0 { 0.42 } else { 0.0 });
            gl.draw_arrays(Gl::TRIANGLES, 0, 3);
            src = l;
        }
        let p = self.usa("sube");
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE);
        for i in (1..self.cadena.len()).rev() {
            let (a, b) = (&self.cadena[i], &self.cadena[i - 1]);
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&b.fb));
            gl.viewport(0, 0, b.w, b.h);
            gl.bind_texture(Gl::TEXTURE_2D, Some(&a.tex));
            self.i1(p, "u_a", 0);
            self.f2(p, "u_e", 0.5 / a.w as f32, 0.5 / a.h as f32);
            gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        }
        gl.disable(Gl::BLEND);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, w, h);
        let p = self.usa("final");
        gl.bind_texture(Gl::TEXTURE_2D, Some(&e.tex));
        self.i1(p, "u_a", 0);
        gl.active_texture(Gl::TEXTURE3);
        gl.bind_texture(Gl::TEXTURE_2D, self.cadena.first().map(|c| &c.tex));
        self.i1(p, "u_b", 3);
        self.f1(p, "u_flor", luz.flor * (1.0 - 0.7 * cam.fino() as f32) / self.cadena.len().max(1) as f32 * 1.7);
        self.f1(p, "u_expo", luz.expo);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.active_texture(Gl::TEXTURE3);
        gl.bind_texture(Gl::TEXTURE_2D, None);
        Ok(())
    }
}

pub fn origen(k: (i32, i32)) -> (f64, f64) {
    (k.0 as f64 * LADO, k.1 as f64 * LADO)
}
pub const PASO_TESELA: f64 = PASO;

fn matriz_sombra(l: [f32; 3], r: f32) -> M4 {
    // Base ortonormal con el sol como eje z.
    let k = (l[0] * l[0] + l[1] * l[1]).sqrt().max(1e-4);
    let a = [-l[1] / k, l[0] / k, 0.0];
    let b = [l[1] * a[2] - l[2] * a[1], l[2] * a[0] - l[0] * a[2], l[0] * a[1] - l[1] * a[0]];
    let z = r * 2.0 + 400.0;
    [
        a[0] / r, b[0] / r, -l[0] / z, 0.0, a[1] / r, b[1] / r, -l[1] / z, 0.0, a[2] / r, b[2] / r, -l[2] / z, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn textura(gl: &Gl, filtro: u32) -> R<WebGlTexture> {
    let t = gl.create_texture().ok_or("textura")?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
    for (k, v) in [(Gl::TEXTURE_MIN_FILTER, filtro), (Gl::TEXTURE_MAG_FILTER, filtro), (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE), (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE)] {
        gl.tex_parameteri(Gl::TEXTURE_2D, k, v as i32);
    }
    Ok(t)
}

fn compila(gl: &Gl, v: &str, f: &str) -> R<Programa> {
    let p = gl.create_program().ok_or("programa")?;
    for (t, s) in [(Gl::VERTEX_SHADER, v), (Gl::FRAGMENT_SHADER, f)] {
        let x = gl.create_shader(t).ok_or("sombreador")?;
        gl.shader_source(&x, s);
        gl.compile_shader(&x);
        if !gl.get_shader_parameter(&x, Gl::COMPILE_STATUS).as_bool().unwrap_or(false) {
            return Err(gl.get_shader_info_log(&x).unwrap_or_default());
        }
        gl.attach_shader(&p, &x);
    }
    gl.link_program(&p);
    if !gl.get_program_parameter(&p, Gl::LINK_STATUS).as_bool().unwrap_or(false) {
        return Err(gl.get_program_info_log(&p).unwrap_or_default());
    }
    Ok(Programa { p, u: RefCell::new(HashMap::new()) })
}
