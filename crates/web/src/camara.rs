//! Cámara orbital sobre un mundo en metros. Todo en f64; a la GPU solo llegan posiciones relativas al objetivo.

pub type M4 = [f32; 16];
pub const FOV: f64 = 0.72;

pub fn por(a: &M4, b: &M4) -> M4 {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for f in 0..4 {
            o[c * 4 + f] = (0..4).map(|k| a[k * 4 + f] * b[c * 4 + k]).sum();
        }
    }
    o
}
pub fn aplica(m: &M4, p: [f32; 3]) -> [f32; 4] {
    let mut o = [0.0; 4];
    for (f, v) in o.iter_mut().enumerate() {
        *v = m[f] * p[0] + m[4 + f] * p[1] + m[8 + f] * p[2] + m[12 + f];
    }
    o
}
fn cruz(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn punto(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camara {
    pub x: f64,
    pub y: f64,
    pub dist: f64,
    /// Rumbo hacia el que se mira: 0 norte, crece hacia el este.
    pub rumbo: f64,
    /// Ángulo sobre el horizonte: π/2 es cenital.
    pub altura: f64,
    /// Desplazamiento del centro (en −1…1): deja el objetivo en la parte libre, junto a los paneles.
    pub dx: f64,
    pub dy: f64,
}

pub const CERCA: f64 = 130.0;
pub const LEJOS: f64 = 2_600_000.0;

/// 0 por debajo de `a`, 1 por encima de `b`, suave en medio.
pub fn rampa(v: f64, a: f64, b: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Camara {
    /// 1 a escala de ciudad, donde importa el edificio exacto; 0 en la vista del país, donde luce el conjunto.
    pub fn fino(&self) -> f64 {
        1.0 - rampa(self.dist, 30_000.0, 90_000.0)
    }
    pub fn acota(&mut self) {
        self.dist = self.dist.clamp(CERCA, LEJOS);
        // Muy lejos no se ve el horizonte: la cámara se levanta sola.
        let min = if self.dist > 300_000.0 { 0.75 } else if self.dist > 40_000.0 { 0.45 } else { 0.16 };
        self.altura = self.altura.clamp(min, 1.55);
        self.x = self.x.clamp(-1.3e6, 1.4e6);
        self.y = self.y.clamp(-1.2e6, 1.0e6);
    }
    /// (derecha, arriba, delante)
    pub fn ejes(&self) -> [[f64; 3]; 3] {
        let (s, c) = self.rumbo.sin_cos();
        let (sa, ca) = self.altura.sin_cos();
        let f = [s * ca, c * ca, -sa];
        let r = [c, -s, 0.0];
        [r, cruz(r, f), f]
    }
    /// Posición del ojo respecto al objetivo.
    pub fn ojo(&self) -> [f64; 3] {
        let f = self.ejes()[2];
        [-f[0] * self.dist, -f[1] * self.dist, -f[2] * self.dist]
    }
    pub fn matriz(&self, aspecto: f64) -> M4 {
        let [r, u, f] = self.ejes();
        let e = self.ojo();
        let v: M4 = [
            r[0] as f32, u[0] as f32, -f[0] as f32, 0.0,
            r[1] as f32, u[1] as f32, -f[1] as f32, 0.0,
            r[2] as f32, u[2] as f32, -f[2] as f32, 0.0,
            -punto(r, e) as f32, -punto(u, e) as f32, punto(f, e) as f32, 1.0,
        ];
        let (n, l) = (self.dist * 0.03, self.dist * 24.0 + 9000.0);
        let t = 1.0 / (FOV / 2.0).tan();
        let mut p = [0.0f32; 16];
        p[0] = (t / aspecto) as f32;
        p[5] = t as f32;
        p[8] = -self.dx as f32;
        p[9] = -self.dy as f32;
        p[10] = ((l + n) / (n - l)) as f32;
        p[11] = -1.0;
        p[14] = (2.0 * l * n / (n - l)) as f32;
        por(&p, &v)
    }
    /// Dónde toca el suelo el rayo de un punto de la pantalla (en −1…1). Relativo al objetivo.
    pub fn suelo(&self, nx: f64, ny: f64, aspecto: f64) -> Option<(f64, f64)> {
        let [r, u, f] = self.ejes();
        let (nx, ny) = (nx - self.dx, ny - self.dy);
        let t = (FOV / 2.0).tan();
        let d: Vec<f64> = (0..3).map(|i| f[i] + r[i] * nx * t * aspecto + u[i] * ny * t).collect();
        let e = self.ojo();
        // Cerca del horizonte un píxel son kilómetros: ahí no se arrastra.
        if d[2] > -0.04 {
            return None;
        }
        let k = -e[2] / d[2];
        Some((e[0] + d[0] * k, e[1] + d[1] * k))
    }
}

/// Vuelo suave entre dos cámaras (van Wijk y Nuij): se aleja lo justo para ver el camino.
#[derive(Clone, Copy)]
pub struct Vuelo {
    a: Camara,
    b: Camara,
    u: f64,
    s: f64,
    r0: f64,
    giro: f64,
    pub t0: f64,
    pub dura: f64,
}
const RHO: f64 = 1.25;

impl Vuelo {
    pub fn nuevo(a: Camara, b: Camara, t0: f64, ritmo: f64) -> Vuelo {
        let u = (b.x - a.x).hypot(b.y - a.y);
        let (w0, w1) = (a.dist, b.dist);
        let (s, r0) = if u < w0.min(w1) * 1e-3 {
            ((w1 / w0).ln().abs() / RHO, 0.0)
        } else {
            let r2 = RHO * RHO;
            let b0 = (w1 * w1 - w0 * w0 + r2 * r2 * u * u) / (2.0 * w0 * r2 * u);
            let b1 = (w1 * w1 - w0 * w0 - r2 * r2 * u * u) / (2.0 * w1 * r2 * u);
            let r0 = -b0.asinh();
            ((-b1.asinh() - r0) / RHO, r0)
        };
        let mut g = (b.rumbo - a.rumbo) % std::f64::consts::TAU;
        if g > std::f64::consts::PI {
            g -= std::f64::consts::TAU;
        } else if g < -std::f64::consts::PI {
            g += std::f64::consts::TAU;
        }
        Vuelo { a, b, u, s, r0, giro: g, t0, dura: (s * 620.0).clamp(700.0, 5200.0) * ritmo }
    }
    pub fn en(&self, t: f64) -> (Camara, bool) {
        let k = ((t - self.t0) / self.dura).clamp(0.0, 1.0);
        if k >= 1.0 {
            return (self.b, true);
        }
        let k = k * k * k * (k * (k * 6.0 - 15.0) + 10.0);
        let s = k * self.s;
        let (a, b) = (self.a, self.b);
        let (w, f) = if self.u < a.dist.min(b.dist) * 1e-3 {
            (a.dist * (b.dist / a.dist).powf(k), k)
        } else {
            let w = a.dist * self.r0.cosh() / (RHO * s + self.r0).cosh();
            let u = a.dist / (RHO * RHO) * (self.r0.cosh() * (RHO * s + self.r0).tanh() - self.r0.sinh());
            (w, u / self.u)
        };
        let mut c = Camara {
            x: a.x + (b.x - a.x) * f,
            y: a.y + (b.y - a.y) * f,
            dist: w,
            rumbo: a.rumbo + self.giro * k,
            altura: a.altura + (b.altura - a.altura) * k,
            dx: a.dx,
            dy: a.dy,
        };
        c.acota();
        (c, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(x: f64, y: f64, dist: f64) -> Camara {
        Camara { x, y, dist, rumbo: 0.4, altura: 0.8, dx: 0.0, dy: 0.0 }
    }
    #[test]
    fn el_objetivo_queda_en_el_centro() {
        let m = c(0.0, 0.0, 1000.0).matriz(1.5);
        let p = aplica(&m, [0.0, 0.0, 0.0]);
        assert!(p[0].abs() / p[3] < 1e-4 && p[1].abs() / p[3] < 1e-4 && (p[3] - 1000.0).abs() < 0.5);
        // Al norte del objetivo, mirando casi al norte: más arriba en pantalla.
        let q = aplica(&m, [0.0, 100.0, 0.0]);
        assert!(q[1] / q[3] > 0.0);
    }
    #[test]
    fn suelo_y_proyeccion_son_inversas() {
        let k = Camara { dx: 0.2, dy: -0.1, ..c(0.0, 0.0, 800.0) };
        let (x, y) = k.suelo(0.3, -0.4, 1.6).unwrap();
        let p = aplica(&k.matriz(1.6), [x as f32, y as f32, 0.0]);
        assert!((p[0] / p[3] - 0.3).abs() < 1e-3 && (p[1] / p[3] + 0.4).abs() < 1e-3);
    }
    #[test]
    fn vuelo_llega_y_se_eleva() {
        let v = Vuelo::nuevo(c(0.0, 0.0, 500.0), c(50_000.0, 0.0, 700.0), 0.0, 1.0);
        let (i, _) = v.en(0.0);
        assert!(i.x.abs() < 1.0 && (i.dist - 500.0).abs() < 1.0);
        let (casi, _) = v.en(v.dura * 0.9999);
        assert!((casi.x - 50_000.0).abs() < 50.0 && (casi.dist - 700.0).abs() < 10.0, "{casi:?}");
        assert!(v.en(v.dura / 2.0).0.dist > 5000.0);
        assert!(v.en(v.dura).1);
        // Sin desplazamiento, solo acercarse.
        let v = Vuelo::nuevo(c(5.0, 5.0, 9000.0), c(5.0, 5.0, 300.0), 0.0, 1.0);
        assert!((v.en(v.dura * 0.9999).0.dist - 300.0).abs() < 5.0);
    }
}
