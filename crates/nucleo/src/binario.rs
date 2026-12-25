//! Formato de las teselas: enteros de longitud variable y diferencias entre vértices.
//! Coordenadas en cuartos de metro respecto a la esquina de la tesela.

pub const LADO: f64 = 1500.0;
pub const PASO: f64 = 0.25;

#[derive(Default)]
pub struct Escritor(pub Vec<u8>);
impl Escritor {
    pub fn u(&mut self, mut v: u32) {
        while v >= 128 {
            self.0.push(v as u8 | 128);
            v >>= 7;
        }
        self.0.push(v as u8);
    }
    pub fn i(&mut self, v: i32) {
        self.u(((v << 1) ^ (v >> 31)) as u32);
    }
}

/// Lector tolerante: pasado el final devuelve ceros y `ok` queda en falso.
pub struct Lector<'a> {
    pub b: &'a [u8],
    pub p: usize,
    pub ok: bool,
}
impl<'a> Lector<'a> {
    pub fn nuevo(b: &'a [u8]) -> Self {
        Lector { b, p: 0, ok: true }
    }
    pub fn u(&mut self) -> u32 {
        let (mut v, mut s) = (0u32, 0);
        loop {
            let Some(&c) = self.b.get(self.p) else {
                self.ok = false;
                return 0;
            };
            self.p += 1;
            v |= ((c & 127) as u32) << s;
            if c < 128 {
                return v;
            }
            s += 7;
            if s > 28 {
                self.ok = false;
                return 0;
            }
        }
    }
    pub fn i(&mut self) -> i32 {
        let v = self.u();
        (v >> 1) as i32 ^ -((v & 1) as i32)
    }
}

pub type Anillo = Vec<(i32, i32)>;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Edificio {
    /// Cota de arranque y de coronación, en cuartos de metro.
    pub base: u32,
    pub alto: u32,
    /// Grupo de empresas + 1; 0 si no aloja a ninguna.
    pub grupo: u32,
    pub anillos: Vec<Anillo>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tesela {
    pub edificios: Vec<Edificio>,
    /// (clase, trazado); clase 0 autovía … 5 calle, 6 ferrocarril.
    pub vias: Vec<(u32, Anillo)>,
    /// (tipo, anillos); 0 agua, 1 verde.
    pub suelo: Vec<(u32, Vec<Anillo>)>,
}

fn escribe_anillo(w: &mut Escritor, a: &Anillo, c: &mut (i32, i32)) {
    w.u(a.len() as u32);
    for &(x, y) in a {
        w.i(x - c.0);
        w.i(y - c.1);
        *c = (x, y);
    }
}
fn lee_anillo(r: &mut Lector, c: &mut (i32, i32)) -> Anillo {
    let n = r.u() as usize;
    let mut a = Vec::with_capacity(n.min(r.b.len()));
    for _ in 0..n {
        if !r.ok {
            break;
        }
        c.0 = c.0.wrapping_add(r.i());
        c.1 = c.1.wrapping_add(r.i());
        a.push(*c);
    }
    a
}

impl Tesela {
    pub fn escribir(&self) -> Vec<u8> {
        let mut w = Escritor::default();
        let mut c = (0, 0);
        w.u(self.edificios.len() as u32);
        for e in &self.edificios {
            w.u(e.base);
            w.u(e.alto);
            w.u(e.grupo);
            w.u(e.anillos.len() as u32);
            e.anillos.iter().for_each(|a| escribe_anillo(&mut w, a, &mut c));
        }
        w.u(self.vias.len() as u32);
        for (k, a) in &self.vias {
            w.u(*k);
            escribe_anillo(&mut w, a, &mut c);
        }
        w.u(self.suelo.len() as u32);
        for (k, l) in &self.suelo {
            w.u(*k);
            w.u(l.len() as u32);
            l.iter().for_each(|a| escribe_anillo(&mut w, a, &mut c));
        }
        w.0
    }

    pub fn leer(b: &[u8]) -> Option<Tesela> {
        let mut r = Lector::nuevo(b);
        let mut c = (0, 0);
        let mut t = Tesela::default();
        for _ in 0..r.u() {
            let (base, alto, grupo, n) = (r.u(), r.u(), r.u(), r.u());
            let mut anillos = Vec::new();
            for _ in 0..n {
                if !r.ok {
                    return None;
                }
                anillos.push(lee_anillo(&mut r, &mut c));
            }
            t.edificios.push(Edificio { base, alto, grupo, anillos });
            if !r.ok {
                return None;
            }
        }
        for _ in 0..r.u() {
            let k = r.u();
            t.vias.push((k, lee_anillo(&mut r, &mut c)));
            if !r.ok {
                return None;
            }
        }
        for _ in 0..r.u() {
            let (k, n) = (r.u(), r.u());
            let mut l = Vec::new();
            for _ in 0..n {
                if !r.ok {
                    return None;
                }
                l.push(lee_anillo(&mut r, &mut c));
            }
            t.suelo.push((k, l));
        }
        r.ok.then_some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ida_y_vuelta() {
        let t = Tesela {
            edificios: vec![Edificio { base: 0, alto: 700, grupo: 3, anillos: vec![vec![(0, 0), (400, -3), (6000, 6000)], vec![(1, 1), (2, 2), (3, 1)]] }],
            vias: vec![(2, vec![(5, 5), (-70000, 9)])],
            suelo: vec![(1, vec![vec![(1, 2), (3, 4), (5, 9)]])],
        };
        let b = t.escribir();
        assert_eq!(Tesela::leer(&b).unwrap(), t);
        for n in 0..b.len() {
            assert!(Tesela::leer(&b[..n]).is_none(), "cortada en {n}");
        }
    }
}
