//! Afinidad entre socios: quién se parece a quién y con quién tiene sentido un café.
use crate::geo::distancia;
use crate::modelo::Empresa;
use std::collections::{HashMap, HashSet};

pub struct Afinidad {
    /// Peso inverso a lo común que es la etiqueta: «drones» une más que «mantenimiento».
    idf: HashMap<String, f32>,
}

fn etiquetas(e: &Empresa) -> HashSet<&str> {
    e.servicios.iter().chain(&e.categorias).map(|s| s.as_str()).collect()
}

/// (empresa, puntuación, motivo)
pub type Sugerencia = (usize, f32, String);

impl Afinidad {
    pub fn nueva(es: &[Empresa]) -> Self {
        let mut n: HashMap<String, f32> = HashMap::new();
        for e in es {
            for t in etiquetas(e) {
                *n.entry(t.to_string()).or_default() += 1.0;
            }
        }
        let total = es.len() as f32;
        n.values_mut().for_each(|v| *v = (total / *v).ln().max(0.1));
        Afinidad { idf: n }
    }

    fn norma(&self, t: &HashSet<&str>) -> f32 {
        t.iter().map(|x| self.idf.get(*x).copied().unwrap_or(0.0).powi(2)).sum::<f32>().sqrt()
    }

    /// Ofrecen algo parecido: alternativas para pedir presupuesto o aliarse.
    pub fn parecidas(&self, es: &[Empresa], i: usize, n: usize) -> Vec<Sugerencia> {
        let a = etiquetas(&es[i]);
        let na = self.norma(&a);
        if na == 0.0 {
            return Vec::new();
        }
        let mut r: Vec<Sugerencia> = Vec::new();
        for (j, e) in es.iter().enumerate() {
            if j == i {
                continue;
            }
            let b = etiquetas(e);
            let nb = self.norma(&b);
            let mut comunes: Vec<&str> = a.intersection(&b).copied().collect();
            if comunes.is_empty() || nb == 0.0 {
                continue;
            }
            comunes.sort_by(|x, y| self.idf[*y].total_cmp(&self.idf[*x]).then(x.cmp(y)));
            let s: f32 = comunes.iter().map(|x| self.idf[*x].powi(2)).sum::<f32>() / (na * nb);
            comunes.truncate(2);
            r.push((j, s, comunes.join(" · ")));
        }
        ordena(r, n)
    }

    /// Resuelven necesidades que esta empresa no cubre, y están cerca. No es competencia: es red.
    pub fn complementarias(&self, es: &[Empresa], i: usize, n: usize) -> Vec<Sugerencia> {
        let yo = &es[i];
        let propias: HashSet<&str> = yo.necesidades.iter().map(|s| s.as_str()).collect();
        let mias = etiquetas(yo);
        let mut r: Vec<Sugerencia> = Vec::new();
        for (j, e) in es.iter().enumerate() {
            if j == i || e.sector == yo.sector {
                continue;
            }
            let nuevas: Vec<&str> = e.necesidades.iter().map(|s| s.as_str()).filter(|s| !propias.contains(s)).collect();
            if nuevas.is_empty() {
                continue;
            }
            let km = distancia(yo.lat, yo.lon, e.lat, e.lon) / 1000.0;
            let solape = etiquetas(e).intersection(&mias).count() as f32;
            let s = (nuevas.len().min(3) as f32) / (1.0 + km as f32 / 3.0) / (1.0 + solape);
            r.push((j, s, nuevas[0].to_string()));
        }
        // Variedad: no más de una sugerencia por necesidad.
        let mut vistas = HashSet::new();
        ordena(r, usize::MAX).into_iter().filter(|x| vistas.insert(x.2.clone())).take(n).collect()
    }
}

fn ordena(mut r: Vec<Sugerencia>, n: usize) -> Vec<Sugerencia> {
    r.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    r.truncate(n);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(sector: &str, serv: &[&str], nec: &[&str], lat: f64) -> Empresa {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Empresa { sector: sector.into(), servicios: v(serv), necesidades: v(nec), lat, lon: -5.99, ..Default::default() }
    }
    #[test]
    fn sugiere() {
        let es = [
            e("A", &["drones", "mantenimiento"], &["x"], 37.38),
            e("B", &["mantenimiento", "limpieza"], &["y"], 37.38),
            e("C", &["drones"], &["y"], 38.9),
            e("A", &["limpieza"], &["z"], 37.38),
        ];
        let a = Afinidad::nueva(&es);
        assert_eq!(a.parecidas(&es, 0, 5)[0].0, 2, "la etiqueta rara manda");
        let c = a.complementarias(&es, 0, 5);
        assert_eq!(c.len(), 1, "una por necesidad y ninguna del mismo sector");
        assert_eq!(c[0].0, 1, "la cercana");
    }
}
