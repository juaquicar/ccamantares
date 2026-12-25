//! Descarga lo que hace falta para levantar la ciudad. Todo queda en caché; nada se publica aquí.
use crate::red::{bajar, cache, con_cache, en_paralelo, Res};
use antares_nucleo::geo::{latlon_a_utm, utm_a_latlon};
use antares_nucleo::modelo::Directorio;
use std::collections::BTreeSet;

/// Recuadro metropolitano: sur, oeste, norte, este.
pub const METRO: [f64; 4] = [37.22, -6.24, 37.53, -5.78];

pub fn directorio() -> Res<Directorio> {
    Ok(serde_json::from_slice(&std::fs::read("web/datos/empresas.json")?)?)
}

pub fn huso(lon: f64) -> u32 {
    ((lon + 180.0) / 6.0).floor() as u32 + 1
}

/// Celdas UTM de 1 km a menos de 420 m de alguna sede.
pub fn celdas(d: &Directorio) -> Vec<(u32, i32, i32)> {
    let mut s = BTreeSet::new();
    for e in &d.empresas {
        let h = huso(e.lon);
        let (x, y) = latlon_a_utm(h, e.lat, e.lon);
        for dx in [-420.0, 0.0, 420.0] {
            for dy in [-420.0, 0.0, 420.0] {
                s.insert((h, ((x + dx) / 1000.0).floor() as i32, ((y + dy) / 1000.0).floor() as i32));
            }
        }
    }
    s.into_iter().collect()
}

/// Bizkaia tiene catastro propio, y Elche y Cartagena no salen en el índice provincial: edificios de OSM.
pub fn sin_catastro(lat: f64, lon: f64) -> bool {
    (lat > 42.9 && lon > -3.3 && lon < -2.4) || (lat > 38.1 && lat < 38.4 && lon > -0.9) || (lat > 37.5 && lat < 37.8 && lon > -1.3)
}

pub fn ejecutar() -> Res<()> {
    let d = directorio()?;
    let municipios = std::fs::read_to_string("datos/municipios.txt")?;
    let municipios: Vec<&str> = municipios.lines().filter(|l| l.len() > 6).collect();
    en_paralelo(5, &municipios, |m| {
        let c = &m[..5];
        let u = format!("https://www.catastro.hacienda.gob.es/INSPIRE/Buildings/{}/{}/A.ES.SDGC.BU.{c}.zip", &c[..2], m.replace(' ', "%20").replace('Ñ', "%C3%91"));
        if let Err(e) = con_cache(&format!("catastro/{c}.zip"), &u, None) {
            eprintln!("{m}: {e}");
        }
    });
    for f in ["ne_10m_admin_1_states_provinces", "ne_50m_admin_0_countries"] {
        con_cache(&format!("ne/{f}.geojson"), &format!("https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/{f}.geojson"), None)?;
    }

    let [s, o, n, e] = METRO;
    let m = format!("{s},{o},{n},{e}");
    let mut osm = vec![
        ("osm/metro_vias.json".to_string(), format!("[out:json][timeout:200][bbox:{m}];(way[highway~\"^(motorway|trunk|primary|secondary|tertiary)(_link)?$\"];way[railway=rail][!service];);out geom qt;")),
        ("osm/metro_calles.json".to_string(), format!("[out:json][timeout:200][bbox:{m}];way[highway~\"^(residential|unclassified|living_street|pedestrian)$\"];out geom qt;")),
        ("osm/metro_suelo.json".to_string(), format!("[out:json][timeout:200][bbox:{m}];(nwr[natural=water];nwr[waterway=riverbank];nwr[leisure~\"^(park|garden|golf_course)$\"];nwr[natural=wood];nwr[landuse=forest];);out geom qt;")),
    ];
    // Fuera del área metropolitana: recuadros de 1 km alrededor de cada sede, en lotes.
    let lejos: Vec<_> = celdas(&d)
        .into_iter()
        .map(|c| {
            let (a, b) = utm_a_latlon(c.0, c.1 as f64 * 1000.0, c.2 as f64 * 1000.0);
            let (a2, b2) = utm_a_latlon(c.0, c.1 as f64 * 1000.0 + 1000.0, c.2 as f64 * 1000.0 + 1000.0);
            [a.min(a2), b.min(b2), a.max(a2), b.max(b2)]
        })
        .filter(|b| b[0] < s || b[2] > n || b[1] < o || b[3] > e)
        .collect();
    for (i, l) in lejos.chunks(45).enumerate() {
        let mut q = String::from("[out:json][timeout:200];(");
        for b in l {
            let c = format!("({:.5},{:.5},{:.5},{:.5})", b[0], b[1], b[2], b[3]);
            q += &format!("way[highway~\"^(motorway|trunk|primary|secondary|tertiary|residential|unclassified|living_street|pedestrian)(_link)?$\"]{c};nwr[natural=water]{c};nwr[leisure~\"^(park|garden)$\"]{c};");
        }
        osm.push((format!("osm/lejos_{i}_{}.json", l.len()), q + ");out geom qt;"));
    }
    for (i, e) in d.empresas.iter().filter(|e| sin_catastro(e.lat, e.lon)).enumerate() {
        osm.push((format!("osm/edificios_{i}.json"), format!("[out:json][timeout:100];way[building](around:600,{},{});out geom qt;", e.lat, e.lon)));
    }
    en_paralelo(2, &osm, |(f, q)| {
        if std::fs::metadata(cache(f)).is_ok_and(|m| m.len() > 0) {
            return;
        }
        match bajar("https://overpass-api.de/api/interpreter", Some(q)) {
            Ok(b) if b.starts_with(b"{") => {
                let _ = std::fs::write(cache(f), &b);
                println!("{f}: {:.1} MB", b.len() as f64 / 1e6);
            }
            Ok(_) => eprintln!("{f}: respuesta inesperada"),
            Err(e) => eprintln!("{f}: {e}"),
        }
    });
    Ok(())
}
