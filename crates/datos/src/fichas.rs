use crate::red::{bajar, cache, con_cache, en_paralelo, Res};
use antares_nucleo::geo::distancia;
use antares_nucleo::modelo::{Directorio, Empresa, Enlace};
use antares_nucleo::texto::normalizar;
use scraper::{ElementRef, Html, Selector};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const LISTADO: &str = "https://camaradesevilla.com/club-camara-antares/empresas-adheridas/";
pub const COLABORADORAS: &str = "https://camaradesevilla.com/club-camara-antares/empresas-colaboradoras/";

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("selector")
}
fn texto(e: ElementRef) -> String {
    limpia(&e.text().collect::<Vec<_>>().join(" "))
}
fn limpia(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn primero(h: &Html, s: &str) -> String {
    h.select(&sel(s)).next().map(texto).unwrap_or_default()
}

/// El directorio mezcla «pymes|gran_empresa» con «Pymes · Grandes empresas».
fn unifica(s: &str) -> Vec<String> {
    let mut o: Vec<String> = Vec::new();
    for p in s.split(['|', '·']) {
        let n = normalizar(p.trim());
        let v = match n.as_str() {
            "" => continue,
            "pymes" => "Pymes",
            "gran_empresa" | "grandes empresas" => "Grandes empresas",
            "administraciones" | "administraciones publicas" => "Administraciones públicas",
            "autonomos" => "Autónomos",
            "asociaciones" => "Asociaciones",
            "sevilla" => "Sevilla",
            "andalucia" => "Andalucía",
            "nacional" => "Nacional",
            "internacional" => "Internacional",
            _ => p.trim(),
        };
        if !o.iter().any(|x| x == v) {
            o.push(v.to_string());
        }
    }
    o
}

/// Solo http(s): la dirección acaba en un enlace de la página.
fn url_segura(u: &str) -> String {
    let u = u.trim();
    // Alguna ficha trae una dirección postal en el campo de la web.
    let sitio = u.split("//").nth(1).unwrap_or("").split('/').next().unwrap_or("");
    if (u.starts_with("https://") || u.starts_with("http://")) && sitio.contains('.') && !sitio.contains(['%', ',']) && !u.contains(['"', '<', '>', ' ']) {
        u.to_string()
    } else {
        String::new()
    }
}

fn anio(s: &str) -> Option<u16> {
    let a: u16 = s.trim().strip_prefix("Desde ")?.trim().parse().ok()?;
    (1980..=2100).contains(&a).then_some(a)
}

fn titulo(s: &str) -> String {
    let mut o = String::new();
    for (i, p) in s.split_whitespace().enumerate() {
        let l = p.to_lowercase();
        if i > 0 {
            o.push(' ');
        }
        if i > 0 && ["de", "del", "la", "las", "los", "el", "y"].contains(&l.as_str()) {
            o += &l;
        } else {
            let mut c = l.chars();
            if let Some(a) = c.next() {
                o.extend(a.to_uppercase());
                o += c.as_str();
            }
        }
    }
    match o.as_str() {
        "Malaga" => "Málaga".into(),
        "Cordoba" => "Córdoba".into(),
        "Cadiz" => "Cádiz".into(),
        "Jaen" => "Jaén".into(),
        "Almeria" => "Almería".into(),
        "Gerona" => "Girona".into(),
        "La Coruña" => "A Coruña".into(),
        _ => o,
    }
}

pub fn interpretar(slug: &str, html: &str) -> Empresa {
    let h = Html::parse_document(html);
    let mut e = Empresa { slug: slug.into(), nombre: primero(&h, ".cca-fc-title"), resumen: primero(&h, ".cca-fc-intro"), ..Default::default() };
    if e.resumen.is_empty() {
        let p = primero(&h, ".cca-fc-prose p");
        e.resumen = p.chars().take(280).collect::<String>() + if p.chars().count() > 280 { "…" } else { "" };
    }
    e.alta = html.split("\"datePublished\":\"").nth(1).and_then(|s| s.get(..10)).filter(|s| s.bytes().all(|b| b.is_ascii_digit() || b == b'-')).unwrap_or("").into();
    e.desde = anio(&primero(&h, ".cca-fc-fundacion"));
    let lugar = h.select(&sel(".cca-fc-hero-meta span")).nth(1).map(texto).unwrap_or_default();
    let mut l = lugar.split('·').map(titulo);
    e.localidad = l.next().unwrap_or_default();
    e.provincia = l.next().unwrap_or_default();
    const CAPITALES: [&str; 8] = ["Huelva", "Málaga", "Córdoba", "Cádiz", "Jaén", "Almería", "Granada", "Madrid"];
    if e.provincia.is_empty() && CAPITALES.contains(&e.localidad.as_str()) {
        e.provincia = e.localidad.clone();
    }
    e.tipos = h.select(&sel(".cca-fc-company-types span")).map(texto).collect();
    let etiquetas = |c: &str| -> Vec<String> {
        h.select(&sel(&format!(".cca-fc-tags--{c} a"))).map(|a| limpia(&a.text().next().unwrap_or("").replace('↗', ""))).filter(|s| !s.is_empty()).collect()
    };
    let mayus = |s: String| {
        let mut c = s.chars();
        c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    e.categorias = etiquetas("category");
    e.servicios = etiquetas("service").into_iter().map(mayus).collect();
    e.necesidades = etiquetas("need");
    for d in h.select(&sel(".cca-fc-detail")) {
        let k = d.select(&sel(".cca-fc-detail-label")).next().map(texto).unwrap_or_default();
        let v = d.children().filter_map(ElementRef::wrap).nth(1);
        let t = v.map(texto).unwrap_or_default();
        match k.as_str() {
            // «Actividad Principal» es el rótulo del campo vacío.
            "Sector" => e.sector = if t == "Actividad Principal" { "Sector sin indicar".into() } else { t },
            "Trabajamos con" => e.clientes = unifica(&t),
            "Ámbito de actuación" => e.ambito = unifica(&t),
            "Modalidad" => e.modalidad = t,
            // Los de personas físicas empiezan por cifra (o X, Y, Z): son datos personales y se descartan.
            "CIF" if t.starts_with(|c: char| "ABCDEFGHJNPQRSUVW".contains(c)) => e.cif = t,
            "Ubicación" => e.direccion = v.and_then(|x| x.text().next()).map(limpia).unwrap_or_default().trim_end_matches([',', ' ']).to_string(),
            "Web oficial" => e.web = v.and_then(|x| x.value().attr("href")).map(url_segura).unwrap_or_default(),
            _ => {}
        }
    }
    for a in h.select(&sel(".cca-fc-social-link")) {
        let tipo = a.select(&sel("span:not([aria-hidden])")).next().map(texto).unwrap_or_default();
        let url = a.value().attr("href").map(url_segura).unwrap_or_default();
        if !url.is_empty() && !tipo.is_empty() {
            e.redes.push(Enlace { tipo: tipo.replace("X (Twitter)", "X"), url });
        }
    }
    e.logo = h.select(&sel(".cca-fc-logo img")).next().and_then(|i| i.value().attr("src")).map(url_segura).unwrap_or_default();
    e.oferta = h.select(&sel(".cca-fc-offer h3")).next().map(texto).filter(|s| !s.is_empty());
    if let Some(u) = h.select(&sel(".cca-fc-map-frame iframe")).next().and_then(|i| i.value().attr("src")) {
        if let Some((la, lo)) = u.split("q=").nth(1).and_then(|q| q.split('&').next()).and_then(|q| q.split_once("%2C")) {
            if let (Ok(a), Ok(o)) = (la.parse(), lo.parse()) {
                (e.lat, e.lon) = (a, o);
            }
        }
    }
    e
}

/// Une en un mismo haz las sedes a menos de 14 m.
fn agrupar(es: &mut [Empresa]) {
    let mut c: Vec<(f64, f64)> = Vec::new();
    for e in es {
        let g = c.iter().position(|&(a, o)| distancia(a, o, e.lat, e.lon) < 14.0).unwrap_or_else(|| {
            c.push((e.lat, e.lon));
            c.len() - 1
        });
        e.grupo = g as u16;
    }
}

fn listado(fichero: &str, url: &str, fresco: bool, minimo: usize) -> Res<BTreeSet<String>> {
    let b = if fresco {
        let b = bajar(url, None)?;
        std::fs::write(cache(fichero), &b)?;
        b
    } else {
        con_cache(fichero, url, None)?
    };
    let s: BTreeSet<String> = Html::parse_document(&String::from_utf8_lossy(&b))
        .select(&sel("#empresasclub-table tbody tr td:first-child a"))
        .filter_map(|a| a.value().attr("href")?.trim_end_matches('/').rsplit('/').next().map(String::from))
        .collect();
    if s.len() < minimo {
        return Err(format!("{url} solo trae {} empresas: ¿ha cambiado la página?", s.len()).into());
    }
    Ok(s)
}

pub fn ejecutar() -> Res<()> {
    // El listado manda: si no está en caché o se pide fresco (ANTARES_FRESCO=1), se vuelve a bajar todo.
    let fresco = std::env::var("ANTARES_FRESCO").is_ok();
    let adheridas = listado("listado.html", LISTADO, fresco, 100)?;
    let colaboradoras = listado("colaboradoras.html", COLABORADORAS, fresco, 5)?;
    let slugs: Vec<String> = adheridas.union(&colaboradoras).cloned().collect();
    let hechas = std::sync::Mutex::new(Vec::new());
    en_paralelo(4, &slugs, |s| {
        let f = format!("fichas/{s}.html");
        if fresco {
            let _ = std::fs::remove_file(cache(&f));
        }
        match con_cache(&f, &format!("https://camaradesevilla.com/empresa/{s}/"), None) {
            Ok(b) => hechas.lock().unwrap().push(interpretar(s, &String::from_utf8_lossy(&b))),
            Err(e) => eprintln!("{s}: {e}"),
        }
    });
    let mut es = hechas.into_inner()?;
    es.sort_by_key(|e| normalizar(&e.nombre));

    #[derive(serde::Deserialize)]
    struct Arreglo {
        lat: f64,
        lon: f64,
        #[serde(default)]
        aprox: bool,
        direccion: Option<String>,
    }
    let arreglos: HashMap<String, Arreglo> = serde_json::from_slice(&std::fs::read("datos/correcciones.json")?)?;
    for e in &mut es {
        e.adherida = adheridas.contains(&e.slug);
        e.colaboradora = colaboradoras.contains(&e.slug);
        if let Some(a) = arreglos.get(&e.slug) {
            (e.lat, e.lon, e.aprox) = (a.lat, a.lon, a.aprox);
            if let Some(d) = &a.direccion {
                e.direccion = d.clone();
            }
        }
    }
    // Control: una sede lejos de la mediana de su localidad suele ser una coordenada equivocada.
    let mut por: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    es.iter().filter(|e| e.lat != 0.0).for_each(|e| por.entry(e.localidad.clone()).or_default().push((e.lat, e.lon)));
    for e in &es {
        if e.lat == 0.0 {
            println!("SIN COORDENADAS {} · {}", e.slug, e.direccion);
            continue;
        }
        let v = &por[&e.localidad];
        let med = |f: fn(&(f64, f64)) -> f64| {
            let mut x: Vec<f64> = v.iter().map(f).collect();
            x.sort_by(f64::total_cmp);
            x[x.len() / 2]
        };
        let km = distancia(e.lat, e.lon, med(|p| p.0), med(|p| p.1)) / 1000.0;
        let sev = distancia(e.lat, e.lon, 37.386, -5.99) / 1000.0;
        if km > 12.0 || (e.provincia == "Sevilla" && sev > 45.0) || (e.provincia != "Sevilla" && sev < 60.0) {
            println!("REVISAR {} · {} ({}) · {} · {:.5},{:.5} · {km:.0} km", e.slug, e.localidad, e.provincia, e.direccion, e.lat, e.lon);
        }
        if e.nombre.is_empty() || e.sector.is_empty() || e.localidad.is_empty() {
            println!("INCOMPLETA {}", e.slug);
        }
    }
    es.retain(|e| e.lat != 0.0);
    agrupar(&mut es);
    let hoy = std::fs::metadata(cache("listado.html"))?.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_secs() / 86400;
    let d = Directorio { fuente: LISTADO.into(), fuente_colaboradoras: COLABORADORAS.into(), capturado: fecha(hoy as i64), empresas: es };
    std::fs::create_dir_all("web/datos")?;
    std::fs::write("web/datos/empresas.json", serde_json::to_string(&d)?)?;
    let con = d.empresas.iter().filter(|e| e.desde.is_some()).count();
    println!("{} colaboradoras", d.empresas.iter().filter(|e| e.colaboradora).count());
    println!("{} empresas, {} con año, {} ofertas, {} grupos", d.empresas.len(), con,
        d.empresas.iter().filter(|e| e.oferta.is_some()).count(), d.empresas.iter().map(|e| e.grupo).max().unwrap_or(0) + 1);
    Ok(())
}

/// Días desde 1970 → AAAA-MM-DD (algoritmo de Hinnant).
fn fecha(d: i64) -> String {
    let z = d + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limpieza() {
        assert_eq!(anio("Desde 1992"), Some(1992));
        assert_eq!(anio("Desde 20026"), None);
        assert_eq!(anio("Desde 215"), None);
        assert_eq!(unifica("Sevilla · Nacional · sevilla|nacional"), ["Sevilla", "Nacional"]);
        assert_eq!(titulo("MAIRENA DEL ALJARAFE"), "Mairena del Aljarafe");
        assert_eq!(url_segura("javascript:alert(1)"), "");
        assert_eq!(url_segura("https://Calle%20Judería,%202"), "");
        assert_eq!(url_segura("https://a.es/x,1%20"), "https://a.es/x,1%20");
        assert_eq!(fecha(20812), "2026-12-25");
    }
    #[test]
    fn ficha() {
        let e = interpretar("x", r#"<script>{"datePublished":"2026-12-15T09:00:00+00:00"}</script><h1 class="cca-fc-title">Uno &amp; Dos</h1><p class="cca-fc-fundacion">Desde 2001</p>
          <div class="cca-fc-hero-meta"><span>S</span><span>SEVILLA · Sevilla</span></div>
          <div class="cca-fc-tags--need"><a>Reducir costes<span aria-hidden="true">↗</span></a></div>
          <div class="cca-fc-detail"><span class="cca-fc-detail-label">CIF</span><span>12345678Z</span></div>
          <div class="cca-fc-detail"><span class="cca-fc-detail-label">Sector</span><span>Energía</span></div>
          <div class="cca-fc-map-frame"><iframe src="https://maps.google.com/maps?q=37.4%2C-5.9&amp;t=m"></iframe></div>"#);
        assert_eq!((e.nombre.as_str(), e.desde, e.localidad.as_str()), ("Uno & Dos", Some(2001), "Sevilla"));
        assert_eq!(e.alta, "2026-12-15");
        assert_eq!(e.necesidades, ["Reducir costes"]);
        assert_eq!(e.cif, "", "un DNI no se recoge");
        assert_eq!((e.lat, e.lon, e.sector.as_str()), (37.4, -5.9, "Energía"));
    }
}
