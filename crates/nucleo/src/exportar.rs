//! La selección, para llevársela a Excel o a QGIS.
use crate::modelo::Empresa;

fn csv(s: &str) -> String {
    // Un campo que empieza por = + - @ lo ejecutaría Excel como fórmula.
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    if s.contains([';', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

pub fn vinculo(e: &Empresa) -> &'static str {
    match (e.adherida, e.colaboradora) {
        (true, true) => "Adherida y colaboradora",
        (_, true) => "Colaboradora",
        _ => "Adherida",
    }
}

pub fn a_csv<'a>(es: impl Iterator<Item = &'a Empresa>) -> String {
    let mut o = String::from("\u{feff}Empresa;Vínculo;Sector;Localidad;Provincia;Dirección;Constitución;Alta en el directorio;Web;Categorías;Servicios;Puede ayudar a;Latitud;Longitud;Ficha\r\n");
    for e in es {
        let c = [
            csv(&e.nombre), vinculo(e).into(), csv(&e.sector), csv(&e.localidad), csv(&e.provincia), csv(&e.direccion),
            e.desde.map(|a| a.to_string()).unwrap_or_default(), e.alta.clone(), csv(&e.web), csv(&e.categorias.join(", ")),
            csv(&e.servicios.join(", ")), csv(&e.necesidades.join(", ")),
            format!("{:.6}", e.lat).replace('.', ","), format!("{:.6}", e.lon).replace('.', ","), url_ficha(&e.slug),
        ];
        o += &c.join(";");
        o += "\r\n";
    }
    o
}

pub fn url_ficha(slug: &str) -> String {
    format!("https://camaradesevilla.com/empresa/{slug}/")
}

fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            c if (c as u32) < 32 => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

pub fn a_geojson<'a>(es: impl Iterator<Item = &'a Empresa>) -> String {
    let f: Vec<String> = es
        .map(|e| {
            format!(
                "{{\"type\":\"Feature\",\"geometry\":{{\"type\":\"Point\",\"coordinates\":[{:.6},{:.6}]}},\"properties\":{{\"empresa\":{},\"vinculo\":{},\"sector\":{},\"localidad\":{},\"constitucion\":{},\"alta_directorio\":{},\"web\":{},\"ficha\":{}}}}}",
                e.lon, e.lat, js(&e.nombre), js(vinculo(e)), js(&e.sector), js(&e.localidad),
                e.desde.map_or("null".into(), |a| a.to_string()), js(&e.alta), js(&e.web), js(&url_ficha(&e.slug))
            )
        })
        .collect();
    format!("{{\"type\":\"FeatureCollection\",\"features\":[{}]}}", f.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escapa() {
        assert_eq!(csv("=SUMA(1)"), "'=SUMA(1)");
        assert_eq!(csv("a;\"b\""), "\"a;\"\"b\"\"\"");
        assert_eq!(js("a\"\n"), "\"a\\\"\\u000a\"");
    }
}
