//! Hornea la ciudad: edificios del Catastro, calles y agua de OSM, y el contorno de la península.
use crate::geografia::{directorio, METRO};
use crate::red::{cache, en_paralelo, Res};
use antares_nucleo::binario::{Anillo, Edificio, Tesela, LADO, PASO};
use antares_nucleo::geo::{a_mundo, utm_a_latlon};
use flate2::{write::DeflateEncoder, Compression};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::sync::Mutex;

type P = (f64, f64);

struct Parte {
    /// Referencia de la parcela: une los cuerpos de un mismo edificio.
    parcela: String,
    anillos: Vec<Vec<P>>,
    alto: f64,
    base: f64,
    grupo: u32,
}

/// ¿Qué puntos interesan? Rejilla de 500 m con las sedes, para no medir contra todas.
struct Cerca {
    m: HashMap<(i32, i32), Vec<P>>,
}
impl Cerca {
    fn nueva(p: &[P]) -> Self {
        let mut m: HashMap<_, Vec<P>> = HashMap::new();
        for q in p {
            m.entry(((q.0 / 500.0).floor() as i32, (q.1 / 500.0).floor() as i32)).or_default().push(*q);
        }
        Cerca { m }
    }
    fn a_menos(&self, p: P, r: f64) -> bool {
        let n = (r / 500.0).ceil() as i32;
        let (i, j) = ((p.0 / 500.0).floor() as i32, (p.1 / 500.0).floor() as i32);
        (i - n..=i + n).any(|a| {
            (j - n..=j + n).any(|b| self.m.get(&(a, b)).is_some_and(|v| v.iter().any(|q| (q.0 - p.0).hypot(q.1 - p.1) < r)))
        })
    }
}

fn en_metro(p: P) -> bool {
    let (a, b) = (a_mundo(METRO[0], METRO[1]), a_mundo(METRO[2], METRO[3]));
    p.0 > a.0 && p.0 < b.0 && p.1 > a.1 && p.1 < b.1
}

fn area(a: &[P]) -> f64 {
    let n = a.len();
    (0..n).map(|i| a[i].0 * a[(i + 1) % n].1 - a[(i + 1) % n].0 * a[i].1).sum::<f64>() / 2.0
}
fn dentro(a: &[P], p: P) -> bool {
    let mut d = false;
    let mut j = a.len() - 1;
    for i in 0..a.len() {
        if (a[i].1 > p.1) != (a[j].1 > p.1) && p.0 < (a[j].0 - a[i].0) * (p.1 - a[i].1) / (a[j].1 - a[i].1) + a[i].0 {
            d = !d;
        }
        j = i;
    }
    d
}
fn a_segmento(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0.0, 1.0) };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}
/// Douglas-Peucker sin recursión.
fn simplifica(v: &[P], tol: f64) -> Vec<P> {
    if v.len() < 3 {
        return v.to_vec();
    }
    let mut q = vec![false; v.len()];
    q[0] = true;
    *q.last_mut().unwrap() = true;
    let mut pila = vec![(0, v.len() - 1)];
    while let Some((a, b)) = pila.pop() {
        let (mut m, mut k) = (tol, 0);
        for i in a + 1..b {
            let d = a_segmento(v[i], v[a], v[b]);
            if d > m {
                (m, k) = (d, i);
            }
        }
        if k > 0 {
            q[k] = true;
            pila.push((a, k));
            pila.push((k, b));
        }
    }
    v.iter().zip(q).filter(|x| x.1).map(|x| *x.0).collect()
}
/// Anillo cerrado → simplificado y sin repetir el primer punto.
fn anillo(mut v: Vec<P>, tol: f64) -> Vec<P> {
    if v.len() > 1 && v.first() == v.last() {
        v.pop();
    }
    if v.len() < 3 {
        return Vec::new();
    }
    // Se parte por el punto más lejano para que la simplificación no dependa de dónde empieza.
    let k = (1..v.len()).max_by(|&a, &b| (v[a].0 - v[0].0).hypot(v[a].1 - v[0].1).total_cmp(&(v[b].0 - v[0].0).hypot(v[b].1 - v[0].1))).unwrap();
    let mut a = simplifica(&v[..=k], tol);
    let mut resto = v[k..].to_vec();
    resto.push(v[0]);
    let b = simplifica(&resto, tol);
    a.extend_from_slice(&b[1..b.len() - 1]);
    if a.len() < 3 { Vec::new() } else { a }
}

fn leer_municipio(codigo: &str, cerca: &Cerca) -> Res<Vec<Parte>> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(cache(&format!("catastro/{codigo}.zip")))?)?;
    let nombre = z.file_names().find(|n| n.ends_with("buildingpart.gml")).ok_or("sin buildingpart")?.to_string();
    let r = BufReader::with_capacity(1 << 20, z.by_name(&nombre)?);
    let entero = codigo == "41900";
    let mut sale = Vec::new();
    let (mut anillos, mut parcela, mut huso, mut l) = (Vec::<Vec<P>>::new(), String::new(), 30, Vec::new());
    let mut r = r;
    loop {
        l.clear();
        if r.read_until(b'\n', &mut l)? == 0 {
            break;
        }
        let t = String::from_utf8_lossy(&l);
        let t = t.trim();
        if t.contains("<bu-ext2d:BuildingPart ") {
            anillos.clear();
        } else if let Some(x) = t.split("<base:localId>").nth(1) {
            parcela = x.split("_part").next().unwrap_or("").to_string();
        } else if let Some(x) = t.split("srsName=\"urn:ogc:def:crs:EPSG::").nth(1) {
            let c: u32 = x.split('"').next().unwrap_or("").parse().unwrap_or(25830);
            huso = c % 100;
        } else if let Some(x) = t.split("<gml:posList").nth(1) {
            let x = x.split('>').nth(1).unwrap_or("").split('<').next().unwrap_or("");
            let n: Vec<f64> = x.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            let v = n.as_chunks::<2>().0.iter().map(|c| {
                let (a, o) = utm_a_latlon(huso, c[0], c[1]);
                a_mundo(a, o)
            });
            anillos.push(v.collect());
        } else if let Some(x) = t.split("numberOfFloorsAboveGround>").nth(1) {
            let pl: f64 = x.split('<').next().unwrap_or("").parse().unwrap_or(0.0);
            let Some(&p) = anillos.first().and_then(|a| a.first()) else { continue };
            if pl < 1.0 || !(entero || cerca.a_menos(p, if en_metro(p) { 650.0 } else { 420.0 })) {
                continue;
            }
            let v: Vec<Vec<P>> = anillos.drain(..).map(|a| anillo(a, 0.35)).filter(|a| a.len() > 2).collect();
            let s = v.first().map_or(0.0, |a| area(a).abs());
            if s < 9.0 {
                continue;
            }
            // El Catastro da plantas, no metros. Una nave de una planta no mide 3 m.
            let alto = if pl == 1.0 && s > 400.0 { 7.0 } else { pl * 3.2 + 0.8 };
            let alto = if codigo == "41900" && pl >= 33.0 { 180.5 } else { alto };
            sale.push(Parte { parcela: parcela.clone(), anillos: v, alto, base: 0.0, grupo: 0 });
        }
    }
    Ok(sale)
}

fn geom(v: &Value) -> Vec<P> {
    v["geometry"].as_array().map(|a| a.iter().filter_map(|p| Some(a_mundo(p["lat"].as_f64()?, p["lon"].as_f64()?))).collect()).unwrap_or_default()
}
/// Une los tramos de una relación en anillos cerrados.
fn cose(mut t: Vec<Vec<P>>) -> Vec<Vec<P>> {
    let igual = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1) < 0.05;
    let mut o = Vec::new();
    while let Some(mut a) = t.pop() {
        while !igual(a[0], *a.last().unwrap()) {
            let f = *a.last().unwrap();
            let Some(k) = t.iter().position(|x| igual(x[0], f) || igual(*x.last().unwrap(), f)) else { break };
            let mut x = t.swap_remove(k);
            if !igual(x[0], f) {
                x.reverse();
            }
            a.extend_from_slice(&x[1..]);
        }
        if a.len() > 3 && igual(a[0], *a.last().unwrap()) {
            o.push(a);
        }
    }
    o
}

#[derive(Default)]
struct Suelo {
    vias: Vec<(u32, Vec<P>)>,
    poligonos: Vec<(u32, Vec<Vec<P>>)>,
}
fn leer_osm(f: &str, s: &mut Suelo) -> Res<()> {
    let j: Value = serde_json::from_slice(&std::fs::read(cache(f))?)?;
    let mut vistos = HashSet::new();
    for e in j["elements"].as_array().ok_or("sin elements")? {
        if !vistos.insert((e["type"].as_str().unwrap_or("").len(), e["id"].as_u64())) {
            continue;
        }
        let t = &e["tags"];
        let g = geom(e);
        if let Some(h) = t["highway"].as_str() {
            let c = match h.trim_end_matches("_link") {
                "motorway" | "trunk" => 0,
                "primary" => 1,
                "secondary" => 2,
                "tertiary" => 3,
                "pedestrian" => 5,
                _ => 4,
            };
            if g.len() > 1 && t["area"] != "yes" && t["tunnel"] != "yes" {
                s.vias.push((c, g));
            }
        } else if t["railway"].is_string() {
            if g.len() > 1 && t["tunnel"] != "yes" {
                s.vias.push((6, g));
            }
        } else {
            let agua = t["natural"] == "water" || t["waterway"].is_string();
            let k = u32::from(!agua);
            if e["type"] == "relation" {
                let toma = |rol: &str| cose(e["members"].as_array().map(|m| m.iter().filter(|x| x["role"] == rol).map(geom).filter(|g| g.len() > 1).collect()).unwrap_or_default());
                let huecos = toma("inner");
                for ext in toma("outer") {
                    let mut v = vec![ext];
                    v.extend(huecos.iter().filter(|h| dentro(&v[0], h[0])).cloned().collect::<Vec<_>>());
                    s.poligonos.push((k, v));
                }
            } else if g.len() > 3 && g.first() == g.last() {
                s.poligonos.push((k, vec![g]));
            }
        }
    }
    Ok(())
}

/// Recorte de Sutherland-Hodgman: de sobra para rellenos.
fn recorta(a: &[P], x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P> {
    let mut v = a.to_vec();
    for lado in 0..4 {
        let d = |p: P| match lado {
            0 => p.0 - x0,
            1 => x1 - p.0,
            2 => p.1 - y0,
            _ => y1 - p.1,
        };
        let mut o = Vec::with_capacity(v.len() + 4);
        for i in 0..v.len() {
            let (p, q) = (v[i], v[(i + 1) % v.len()]);
            let (a, b) = (d(p), d(q));
            if a >= 0.0 {
                o.push(p);
            }
            if (a >= 0.0) != (b >= 0.0) {
                let t = a / (a - b);
                o.push((p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1)));
            }
        }
        v = o;
        if v.is_empty() {
            break;
        }
    }
    v
}

fn cuantiza(v: &[P], o: P, paso: f64) -> Anillo {
    let mut a: Anillo = v.iter().map(|p| (((p.0 - o.0) / paso).round() as i32, ((p.1 - o.1) / paso).round() as i32)).collect();
    a.dedup();
    a
}
fn cuantiza_anillo(v: &[P], o: P, paso: f64) -> Option<Anillo> {
    let mut a = cuantiza(v, o, paso);
    while a.len() > 1 && a.first() == a.last() {
        a.pop();
    }
    (a.len() > 2).then_some(a)
}

fn guarda(f: &str, t: &Tesela) -> Res<usize> {
    let mut d = DeflateEncoder::new(Vec::new(), Compression::best());
    d.write_all(&t.escribir())?;
    let b = d.finish()?;
    std::fs::write(format!("web/datos/{f}"), &b)?;
    Ok(b.len())
}

/// La Giralda: el Catastro la mide en plantas y se queda en nada. Cuerpos según sus medidas publicadas (104 m).
fn giralda() -> Vec<Parte> {
    let c = a_mundo(37.386207, -5.992556);
    [(6.8, 0.0, 51.0), (6.5, 51.0, 70.0), (4.9, 70.0, 82.0), (3.7, 82.0, 90.0), (2.4, 90.0, 97.0), (0.9, 97.0, 104.0)]
        .iter()
        .map(|&(r, base, alto)| Parte {
            parcela: "giralda".into(),
            anillos: vec![vec![(c.0 - r, c.1 - r), (c.0 + r, c.1 - r), (c.0 + r, c.1 + r), (c.0 - r, c.1 + r)]],
            alto,
            base,
            grupo: 0,
        })
        .collect()
}

pub fn ejecutar() -> Res<()> {
    let d = directorio()?;
    let mut grupos: BTreeMap<u16, P> = BTreeMap::new();
    d.empresas.iter().for_each(|e| {
        grupos.entry(e.grupo).or_insert(a_mundo(e.lat, e.lon));
    });
    let cerca = Cerca::nueva(&grupos.values().copied().collect::<Vec<_>>());

    let municipios = std::fs::read_to_string("datos/municipios.txt")?;
    let mut codigos: Vec<&str> = municipios.lines().filter(|l| l.len() > 6).map(|l| &l[..5]).collect();
    codigos.sort_by_key(|c| std::cmp::Reverse(std::fs::metadata(cache(&format!("catastro/{c}.zip"))).map(|m| m.len()).unwrap_or(0)));
    let m = Mutex::new(BTreeMap::new());
    en_paralelo(6, &codigos, |c| match leer_municipio(c, &cerca) {
        Ok(v) => {
            m.lock().unwrap().insert(c.to_string(), v);
        }
        Err(e) => eprintln!("{c}: {e}"),
    });
    let mut partes: Vec<Parte> = m.into_inner()?.into_values().flatten().collect();
    partes.extend(giralda());

    let (mut suelo, mut lejos) = (Suelo::default(), Suelo::default());
    let mut nombres: Vec<String> = std::fs::read_dir(cache("osm"))?.filter_map(|f| f.ok()?.file_name().into_string().ok()).collect();
    nombres.sort();
    for f in &nombres {
        let r = format!("osm/{f}");
        if f.starts_with("edificios") {
            let j: Value = serde_json::from_slice(&std::fs::read(cache(&r))?)?;
            for e in j["elements"].as_array().into_iter().flatten() {
                let a = anillo(geom(e), 0.35);
                let pl = e["tags"]["building:levels"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(3.0);
                if a.len() > 2 && area(&a).abs() > 9.0 {
                    partes.push(Parte { parcela: format!("osm{}", e["id"]), anillos: vec![a], alto: pl * 3.2 + 0.8, base: 0.0, grupo: 0 });
                }
            }
        } else {
            leer_osm(&r, if f.starts_with("metro_") && f != "metro_calles.json" { &mut suelo } else { &mut lejos })?;
        }
    }
    println!("{} cuerpos de edificio, {} + {} vías", partes.len(), suelo.vias.len(), lejos.vias.len());

    // Cada sede enciende su edificio: el que la contiene o el más próximo a menos de 45 m.
    let mut rejilla: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let celda = |p: P| ((p.0 / 200.0).floor() as i32, (p.1 / 200.0).floor() as i32);
    for (i, p) in partes.iter().enumerate() {
        rejilla.entry(celda(p.anillos[0][0])).or_default().push(i);
    }
    let (mut con, mut sin) = (0, Vec::new());
    for (g, &p) in &grupos {
        let c = celda(p);
        let vecinos: Vec<usize> = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (c.0 + a, c.1 + b))).filter_map(|k| rejilla.get(&k)).flatten().copied().collect();
        let dist = |i: usize| -> f64 {
            let a = &partes[i].anillos[0];
            if dentro(a, p) {
                return -partes[i].alto / 1000.0;
            }
            (0..a.len()).map(|k| a_segmento(p, a[k], a[(k + 1) % a.len()])).fold(f64::MAX, f64::min)
        };
        let mejor = vecinos.iter().map(|&i| (dist(i), i)).filter(|x| x.0 < 45.0).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, k)) = mejor else {
            sin.push(*g);
            continue;
        };
        con += 1;
        let parcela = partes[k].parcela.clone();
        let marca: Vec<usize> = vecinos.iter().copied().filter(|&i| partes[i].parcela == parcela && partes[i].grupo == 0 && dist(i) < 60.0).collect();
        marca.into_iter().for_each(|i| partes[i].grupo = *g as u32 + 1);
    }
    println!("{con} grupos con edificio, {} sin él: {:?}", sin.len(), sin);

    let clave = |p: P| ((p.0 / LADO).floor() as i32, (p.1 / LADO).floor() as i32);
    let mut ts: BTreeMap<(i32, i32), Tesela> = BTreeMap::new();
    let q = |v: f64| (v / PASO).round() as u32;
    for p in &partes {
        let k = clave(p.anillos[0][0]);
        let o = (k.0 as f64 * LADO, k.1 as f64 * LADO);
        let a: Vec<Anillo> = p.anillos.iter().filter_map(|a| cuantiza_anillo(a, o, PASO)).collect();
        if !a.is_empty() {
            ts.entry(k).or_default().edificios.push(Edificio { base: q(p.base), alto: q(p.alto), grupo: p.grupo, anillos: a });
        }
    }
    for t in ts.values_mut() {
        // Orden espacial: comprime mejor. Los edificios con sede, al final para encontrarlos fácil.
        t.edificios.sort_by_key(|e| {
            let (x, y) = e.anillos[0][0];
            (e.grupo > 0, y >> 9, x)
        });
    }
    // Fuera de lo metropolitano, y para las calles menores, el suelo va en la tesela.
    for (c, v) in &lejos.vias {
        let v = simplifica(v, 1.0);
        let mut i = 0;
        while i + 1 < v.len() {
            let medio = |i: usize| ((v[i].0 + v[i + 1].0) / 2.0, (v[i].1 + v[i + 1].1) / 2.0);
            let k = clave(medio(i));
            let mut j = i + 1;
            while j + 1 < v.len() && clave(medio(j)) == k {
                j += 1;
            }
            if let Some(t) = ts.get_mut(&k) {
                let a = cuantiza(&v[i..=j], (k.0 as f64 * LADO, k.1 as f64 * LADO), PASO);
                if a.len() > 1 {
                    t.vias.push((*c, a));
                }
            }
            i = j;
        }
    }
    for (c, v) in &lejos.poligonos {
        let (mut a, mut b) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        v[0].iter().for_each(|p| {
            a = (a.0.min(p.0), a.1.min(p.1));
            b = (b.0.max(p.0), b.1.max(p.1));
        });
        let (ka, kb) = (clave(a), clave(b));
        for (k, t) in ts.range_mut((ka.0, i32::MIN)..=(kb.0, i32::MAX)).filter(|x| x.0 .1 >= ka.1 && x.0 .1 <= kb.1) {
            let o = (k.0 as f64 * LADO, k.1 as f64 * LADO);
            let l: Vec<Anillo> = v.iter().filter_map(|r| cuantiza_anillo(&anillo(recorta(r, o.0, o.1, o.0 + LADO, o.1 + LADO), 1.5), o, PASO)).collect();
            if !l.is_empty() {
                t.suelo.push((*c, l));
            }
        }
    }
    let _ = std::fs::remove_dir_all("web/datos/t");
    std::fs::create_dir_all("web/datos/t")?;
    let mut indice = Vec::new();
    let mut total = 0;
    for (k, t) in &ts {
        let n = guarda(&format!("t/{}_{}.bin", k.0, k.1), t)?;
        total += n;
        let alto = t.edificios.iter().map(|e| e.alto).max().unwrap_or(0) as f64 * PASO;
        indice.push(serde_json::json!([k.0, k.1, alto.ceil() as u32, t.edificios.len()]));
    }
    println!("{} teselas, {:.1} MB", ts.len(), total as f64 / 1e6);

    let mut metro = Tesela::default();
    for (c, v) in &suelo.vias {
        let a = cuantiza(&simplifica(v, 2.0), (0.0, 0.0), 1.0);
        if a.len() > 1 {
            metro.vias.push((*c, a));
        }
    }
    for (c, v) in &suelo.poligonos {
        let min = if *c == 0 { 1500.0 } else { 6000.0 };
        if area(&v[0]).abs() > min {
            let l: Vec<Anillo> = v.iter().filter_map(|a| cuantiza_anillo(&anillo(a.clone(), 3.0), (0.0, 0.0), 1.0)).collect();
            if !l.is_empty() {
                metro.suelo.push((*c, l));
            }
        }
    }
    println!("metro: {:.0} KB", guarda("metro.bin", &metro)? as f64 / 1e3);
    println!("iberia: {:.0} KB", guarda("iberia.bin", &iberia()?)? as f64 / 1e3);
    std::fs::write("web/datos/indice.json", serde_json::to_string(&indice)?)?;
    Ok(())
}

/// Provincias y países vecinos, en unidades de 50 m. Tipo 0 España, 1 vecinos, 2 provincia de Sevilla.
fn iberia() -> Res<Tesela> {
    let mut t = Tesela::default();
    let mut mete = |g: &Value, k: u32, tol: f64, caja: Option<[f64; 4]>| {
        let c = &g["coordinates"];
        let pol: Vec<&Value> = if g["type"] == "Polygon" { vec![c] } else { c.as_array().into_iter().flatten().collect() };
        for p in pol {
            let l: Vec<Vec<P>> = p.as_array().into_iter().flatten().map(|r| {
                r.as_array().into_iter().flatten().filter_map(|q| Some(a_mundo(q[1].as_f64()?.clamp(20.0, 60.0), q[0].as_f64()?))).collect::<Vec<P>>()
            }).map(|r| match caja {
                Some([a, b, c, d]) => recorta(&r[..r.len().saturating_sub(1)], a, b, c, d),
                None => r,
            }).collect();
            let a: Vec<Anillo> = l.into_iter().filter_map(|r| cuantiza_anillo(&anillo(r, tol), (0.0, 0.0), 50.0)).collect();
            if !a.is_empty() {
                t.suelo.push((k, a));
            }
        }
    };
    let (a, b) = (a_mundo(26.0, -20.0), a_mundo(47.5, 9.5));
    let j: Value = serde_json::from_slice(&std::fs::read(cache("ne/ne_50m_admin_0_countries.geojson"))?)?;
    for f in j["features"].as_array().ok_or("ne")? {
        if ["PRT", "FRA", "MAR", "AND", "DZA", "SAH", "ITA", "CHE"].contains(&f["properties"]["ADM0_A3"].as_str().unwrap_or("")) {
            mete(&f["geometry"], 1, 900.0, Some([a.0, a.1, b.0, b.1]));
        }
    }
    let j: Value = serde_json::from_slice(&std::fs::read(cache("ne/ne_10m_admin_1_states_provinces.geojson"))?)?;
    for f in j["features"].as_array().ok_or("ne")? {
        let p = &f["properties"];
        if p["adm0_a3"] == "ESP" {
            mete(&f["geometry"], if p["name"] == "Sevilla" { 2 } else { 0 }, 350.0, None);
        }
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometria() {
        let c = vec![(0.0, 0.0), (5.0, 0.01), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)];
        let a = anillo(c, 0.1);
        assert_eq!(a.len(), 4, "{a:?}");
        assert!(dentro(&a, (5.0, 5.0)) && !dentro(&a, (15.0, 5.0)));
        assert_eq!(area(&recorta(&a, 5.0, 5.0, 20.0, 20.0)).abs(), 25.0);
        let t = cose(vec![vec![(0.0, 0.0), (1.0, 0.0)], vec![(0.0, 0.0), (0.0, 1.0)], vec![(0.0, 1.0), (1.0, 0.0)]]);
        assert_eq!((t.len(), t[0].len()), (1, 4));
    }
}
