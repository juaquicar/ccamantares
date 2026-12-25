//! Buscador en memoria: campos con peso, prefijos, sinónimos de calle y una errata.
use crate::modelo::Empresa;
use crate::texto::{normalizar, palabras, raiz, una_errata, utiles};

/// Cómo lo dice la gente → cómo lo dice el directorio.
const SINONIMOS: &[(&str, &[&str])] = &[
    ("abogado", &["juridica", "legal", "derecho"]),
    ("abogada", &["juridica", "legal", "derecho"]),
    ("bufete", &["juridica", "legal", "derecho"]),
    ("gestoria", &["fiscal", "contable", "laboral"]),
    ("contable", &["fiscal"]),
    ("impuesto", &["fiscal"]),
    ("nomina", &["laboral"]),
    ("dinero", &["financiacion", "inversion"]),
    ("prestamo", &["financiacion", "banca"]),
    ("credito", &["financiacion", "banca"]),
    ("banco", &["banca"]),
    ("hacker", &["ciberseguridad"]),
    ("hackeo", &["ciberseguridad"]),
    ("rgpd", &["ciberseguridad", "proteccion"]),
    ("ia", &["inteligencia"]),
    ("chatgpt", &["inteligencia"]),
    ("app", &["software"]),
    ("programador", &["software"]),
    ("informatica", &["software", "tecnologia"]),
    ("gis", &["geografica", "cartografia"]),
    ("placa", &["solar"]),
    ("luz", &["energia", "electricidad"]),
    ("obra", &["construccion"]),
    ("reforma", &["construccion"]),
    ("local", &["inmobiliario"]),
    ("oficina", &["inmobiliario"]),
    ("comida", &["restauracion", "alimentacion", "catering"]),
    ("restaurante", &["restauracion"]),
    ("boda", &["eventos"]),
    ("hotel", &["alojamiento", "turismo"]),
    ("medico", &["salud"]),
    ("clinica", &["salud"]),
    ("curso", &["formacion"]),
    ("idioma", &["formacion", "traduccion"]),
    ("anuncio", &["publicidad", "marketing"]),
    ("publicidad", &["marketing"]),
    ("camion", &["logistica", "transporte"]),
    ("envio", &["logistica", "transporte"]),
    ("exportar", &["exportacion", "internacionalizacion"]),
    ("personal", &["talento", "humanos"]),
    ("trabajador", &["talento", "humanos"]),
];

struct Ficha {
    /// (palabra, peso)
    palabras: Vec<(String, f32)>,
    nombre: String,
}

pub struct Buscador {
    fichas: Vec<Ficha>,
}

impl Buscador {
    pub fn nuevo(empresas: &[Empresa]) -> Self {
        let fichas = empresas
            .iter()
            .map(|e| {
                let mut v: Vec<(String, f32)> = Vec::new();
                let mut mete = |t: &str, peso: f32| {
                    for p in palabras(t) {
                        match v.iter_mut().find(|x| x.0 == p) {
                            Some(x) => x.1 = x.1.max(peso),
                            None => v.push((p, peso)),
                        }
                    }
                };
                mete(&e.nombre, 10.0);
                e.servicios.iter().for_each(|s| mete(s, 6.0));
                e.categorias.iter().for_each(|s| mete(s, 5.0));
                mete(&e.sector, 4.5);
                e.necesidades.iter().for_each(|s| mete(s, 4.0));
                mete(&e.localidad, 4.0);
                mete(&e.direccion, 1.5);
                mete(&e.resumen, 2.0);
                Ficha { palabras: v, nombre: normalizar(&e.nombre) }
            })
            .collect();
        Buscador { fichas }
    }

    /// Índices de más a menos relevante. Todas las palabras tienen que aparecer.
    pub fn buscar(&self, consulta: &str) -> Vec<(usize, f32)> {
        let q = utiles(consulta);
        if q.is_empty() {
            return Vec::new();
        }
        let entera = normalizar(consulta.trim());
        let mut r: Vec<(usize, f32)> = Vec::new();
        for (i, f) in self.fichas.iter().enumerate() {
            let mut total = 0.0;
            let mut todas = true;
            for t in &q {
                let p = puntos(f, t);
                if p == 0.0 {
                    todas = false;
                    break;
                }
                total += p;
            }
            if !todas {
                continue;
            }
            if f.nombre == entera {
                total += 50.0;
            } else if f.nombre.starts_with(&entera) {
                total += 20.0;
            } else if entera.len() > 3 && f.nombre.contains(&entera) {
                total += 10.0;
            }
            r.push((i, total));
        }
        r.sort_by(|a, b| b.1.total_cmp(&a.1).then(self.fichas[a.0].nombre.cmp(&self.fichas[b.0].nombre)));
        r
    }
}

fn puntos(f: &Ficha, t: &str) -> f32 {
    let rt = raiz(t);
    let mut m: f32 = 0.0;
    for (p, peso) in &f.palabras {
        let k = if p == t || raiz(p) == rt {
            1.0
        } else if t.len() >= 2 && p.starts_with(rt) {
            0.7
        } else if t.len() >= 5 && p.len() >= 4 && una_errata(p, t) {
            0.4
        } else {
            continue;
        };
        m = m.max(k * peso);
    }
    if let Some((_, l)) = SINONIMOS.iter().find(|(k, _)| *k == rt || *k == t) {
        for s in *l {
            for (p, peso) in &f.palabras {
                if p == s {
                    // Un sinónimo cuenta por lo que la empresa ofrece, no por cómo se llama su calle.
                    m = m.max(if *peso > 2.0 { 0.8 * peso } else { 0.0 });
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(n: &str, serv: &[&str], sum: &str) -> Empresa {
        Empresa { nombre: n.into(), servicios: serv.iter().map(|s| s.to_string()).collect(), resumen: sum.into(), ..Default::default() }
    }
    #[test]
    fn busca() {
        let b = Buscador::nuevo(&[
            e("Stratos Global Solutions", &["Desarrollo de software"], "Mapas"),
            e("Martínez Letrados", &["Derecho mercantil"], ""),
            e("Mapas del Sur", &[], "software"),
        ]);
        assert_eq!(b.buscar("startos")[0].0, 0, "errata");
        assert_eq!(b.buscar("necesito abogados")[0].0, 1, "sinónimo en plural");
        assert_eq!(b.buscar("martinez")[0].0, 1, "tildes");
        assert_eq!(b.buscar("software").len(), 2);
        assert_eq!(b.buscar("software")[0].0, 0, "el servicio pesa más que el resumen");
        assert!(b.buscar("software panaderia").is_empty(), "todas las palabras");
        assert!(b.buscar("  ").is_empty());
    }
}
