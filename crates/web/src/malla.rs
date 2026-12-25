//! De tesela a memoria de GPU. Cada pared es una instancia de 16 bytes; cada tejado, triángulos de 12.
use antares_nucleo::binario::{Anillo, Tesela};

#[derive(Default)]
pub struct Malla {
    pub paredes: Vec<u8>,
    pub n_paredes: usize,
    pub tejados: Vec<u8>,
    pub indices: Vec<u32>,
    /// Acumulados por edificio, de más a menos importante: de lejos se dibuja solo el principio.
    pub cortes: Vec<(u32, u32)>,
    pub vias: Vec<u8>,
    pub n_vias: usize,
    pub suelo: Vec<u8>,
    pub i_suelo: Vec<u32>,
    /// (grupo, altura en unidades de la tesela)
    pub alturas: Vec<(u32, u32)>,
}

fn area(a: &Anillo) -> i64 {
    let n = a.len();
    (0..n).map(|i| a[i].0 as i64 * a[(i + 1) % n].1 as i64 - a[(i + 1) % n].0 as i64 * a[i].1 as i64).sum()
}
fn i16b(v: &mut Vec<u8>, x: i32) {
    v.extend_from_slice(&(x.clamp(-32768, 32767) as i16).to_le_bytes());
}
fn u16b(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&(x.min(65535) as u16).to_le_bytes());
}
fn triangula(l: &[Anillo]) -> Vec<usize> {
    let mut c: Vec<f64> = Vec::new();
    let mut h = Vec::new();
    for (i, a) in l.iter().enumerate() {
        if i > 0 {
            h.push(c.len() / 2);
        }
        a.iter().for_each(|p| c.extend([p.0 as f64, p.1 as f64]));
    }
    earcutr::earcut(&c, &h, 2).unwrap_or_default()
}

pub fn construir(mut t: Tesela) -> Malla {
    let mut m = Malla::default();
    let mut orden: Vec<(i64, usize)> = t
        .edificios
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let v = e.anillos.first().map_or(0, |a| area(a).abs()) / 100 * (e.alto as i64 + 20);
            (if e.grupo > 0 || e.base > 0 { i64::MAX } else { v }, i)
        })
        .collect();
    orden.sort_by(|a, b| b.cmp(a));
    for (_, i) in orden {
        let e = &mut t.edificios[i];
        let semilla = (i as u32).wrapping_mul(2_654_435_761) >> 24;
        if e.grupo > 0 {
            m.alturas.push((e.grupo - 1, e.alto));
        }
        let v0 = (m.tejados.len() / 12) as u32;
        for (k, a) in e.anillos.iter_mut().enumerate() {
            // Fuera, contra las agujas del reloj; los patios, al revés: así la cara buena mira siempre afuera.
            if (area(a) > 0) != (k == 0) {
                a.reverse();
            }
            for j in 0..a.len() {
                let (p, q) = (a[j], a[(j + 1) % a.len()]);
                for x in [p.0, p.1, q.0, q.1] {
                    i16b(&mut m.paredes, x);
                }
                u16b(&mut m.paredes, e.base);
                u16b(&mut m.paredes, e.alto);
                u16b(&mut m.paredes, e.grupo);
                m.paredes.extend([semilla as u8, 0]);
                m.n_paredes += 1;
                i16b(&mut m.tejados, p.0);
                i16b(&mut m.tejados, p.1);
                u16b(&mut m.tejados, e.alto);
                u16b(&mut m.tejados, e.grupo);
                m.tejados.extend([semilla as u8, 0, 0, 0]);
            }
        }
        m.indices.extend(triangula(&e.anillos).into_iter().map(|x| x as u32 + v0));
        m.cortes.push((m.n_paredes as u32, m.indices.len() as u32));
    }
    // Las principales, encima.
    t.vias.sort_by_key(|v| std::cmp::Reverse(if v.0 == 6 { 7 } else { v.0 }));
    for (n, (c, v)) in t.vias.iter().enumerate() {
        let mut d = 0.0f64;
        for w in v.windows(2) {
            for x in [w[0].0, w[0].1, w[1].0, w[1].1] {
                i16b(&mut m.vias, x);
            }
            u16b(&mut m.vias, d as u32 % 65536);
            m.vias.extend([*c as u8, (n * 37 % 251) as u8]);
            d += ((w[1].0 - w[0].0) as f64).hypot((w[1].1 - w[0].1) as f64);
            m.n_vias += 1;
        }
    }
    // El agua sobre el verde.
    t.suelo.sort_by_key(|s| std::cmp::Reverse(s.0));
    for (k, l) in &t.suelo {
        let v0 = (m.suelo.len() / 8) as u32;
        for p in l.iter().flatten() {
            i16b(&mut m.suelo, p.0);
            i16b(&mut m.suelo, p.1);
            m.suelo.extend([*k as u8, 0, 0, 0]);
        }
        m.i_suelo.extend(triangula(l).into_iter().map(|x| x as u32 + v0));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use antares_nucleo::binario::Edificio;
    #[test]
    fn casa_con_patio() {
        let e = Edificio {
            base: 0,
            alto: 40,
            grupo: 7,
            anillos: vec![vec![(0, 0), (0, 80), (80, 80), (80, 0)], vec![(20, 20), (60, 20), (60, 60), (20, 60)]],
        };
        let m = construir(Tesela { edificios: vec![e], vias: vec![(1, vec![(0, 0), (30, 40), (60, 80)])], suelo: vec![] });
        assert_eq!(m.n_paredes, 8);
        assert_eq!(m.paredes.len(), 8 * 16);
        assert_eq!(m.indices.len(), 8 * 3, "un marco cuadrado son ocho triángulos");
        assert_eq!(m.alturas, [(6, 40)]);
        assert_eq!(m.n_vias, 2);
        assert_eq!(u16::from_le_bytes([m.vias[20], m.vias[21]]), 50, "la distancia sigue de un tramo a otro");
        // La fachada exterior queda contra las agujas del reloj.
        let x = |i: usize| i16::from_le_bytes([m.paredes[i], m.paredes[i + 1]]);
        assert_eq!((x(0), x(2), x(4), x(6)), (80, 0, 80, 80));
    }
}
