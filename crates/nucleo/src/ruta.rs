//! Orden de visitas: vecino más cercano y mejora 2-opt / or-opt sobre un camino abierto.
use crate::geo::distancia;

pub fn longitud(p: &[(f64, f64)], orden: &[usize]) -> f64 {
    orden.windows(2).map(|w| d(p, w[0], w[1])).sum()
}
fn d(p: &[(f64, f64)], a: usize, b: usize) -> f64 {
    distancia(p[a].0, p[a].1, p[b].0, p[b].1)
}

/// Mejor orden encontrado. Con `fijo`, el punto 0 es la salida; si no, se prueba a salir desde cada uno.
pub fn ordenar(p: &[(f64, f64)], fijo: bool) -> Vec<usize> {
    if p.len() < 3 {
        return (0..p.len()).collect();
    }
    let salidas = if fijo { 1 } else { p.len() };
    (0..salidas).map(|s| desde(p, s, fijo)).min_by(|a, b| longitud(p, a).total_cmp(&longitud(p, b))).unwrap()
}

fn desde(p: &[(f64, f64)], s: usize, fijo: bool) -> Vec<usize> {
    let mut quedan: Vec<usize> = (0..p.len()).filter(|&i| i != s).collect();
    let mut o = vec![s];
    while !quedan.is_empty() {
        let u = *o.last().unwrap();
        let k = (0..quedan.len()).min_by(|&a, &b| d(p, u, quedan[a]).total_cmp(&d(p, u, quedan[b]))).unwrap();
        o.push(quedan.swap_remove(k));
    }
    let ini = usize::from(fijo);
    let mut mejor = longitud(p, &o);
    loop {
        let mut mejora = false;
        for i in ini..o.len() {
            for j in i + 1..o.len() {
                o[i..=j].reverse();
                let l = longitud(p, &o);
                if l + 1e-6 < mejor {
                    mejor = l;
                    mejora = true;
                } else {
                    o[i..=j].reverse();
                }
            }
            for j in ini..o.len() {
                let x = o.remove(i);
                o.insert(j, x);
                let l = longitud(p, &o);
                if l + 1e-6 < mejor {
                    mejor = l;
                    mejora = true;
                } else {
                    let x = o.remove(j);
                    o.insert(i, x);
                }
            }
        }
        if !mejora {
            return o;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn en_linea() {
        let p: Vec<_> = [3.0, 0.0, 4.0, 1.0, 2.0].iter().map(|x| (37.0, -6.0 + x * 0.01)).collect();
        let o = ordenar(&p, false);
        assert!(o == [1, 3, 4, 0, 2] || o == [2, 0, 4, 3, 1], "{o:?}");
        assert_eq!(ordenar(&p, true)[0], 0);
    }
    #[test]
    fn igual_que_fuerza_bruta() {
        // 7 puntos pseudoaleatorios: el resultado no puede ser peor que un 3 % sobre el óptimo.
        let mut s = 7u64;
        let mut r = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 40) as f64 / (1u64 << 24) as f64 * 0.1
        };
        for _ in 0..10 {
            let p: Vec<_> = (0..7).map(|_| (37.0 + r(), -6.0 + r())).collect();
            let mut opt = f64::MAX;
            permuta(&mut (0..7).collect(), 0, &mut |o| opt = opt.min(longitud(&p, o)));
            assert!(longitud(&p, &ordenar(&p, false)) <= opt * 1.03);
        }
    }
    fn permuta(v: &mut Vec<usize>, k: usize, f: &mut impl FnMut(&[usize])) {
        if k == v.len() {
            return f(v);
        }
        for i in k..v.len() {
            v.swap(k, i);
            permuta(v, k + 1, f);
            v.swap(k, i);
        }
    }
}
