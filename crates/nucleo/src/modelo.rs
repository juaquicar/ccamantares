//! Lo que se sabe de cada empresa, tal como lo publica el directorio del Club.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Enlace {
    pub tipo: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Empresa {
    pub slug: String,
    pub nombre: String,
    pub sector: String,
    pub localidad: String,
    pub provincia: String,
    pub direccion: String,
    pub lat: f64,
    pub lon: f64,
    /// Año que la ficha publica como «Desde AAAA». `None` si falta o es una errata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desde: Option<u16>,
    pub tipos: Vec<String>,
    pub resumen: String,
    pub categorias: Vec<String>,
    pub servicios: Vec<String>,
    /// «Podemos ayudarte si necesitas…»
    pub necesidades: Vec<String>,
    pub clientes: Vec<String>,
    pub ambito: Vec<String>,
    pub modalidad: String,
    /// Solo de personas jurídicas: los NIF de personas físicas no se recogen.
    pub cif: String,
    pub web: String,
    pub logo: String,
    pub redes: Vec<Enlace>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oferta: Option<String>,
    /// El Club publica dos listados, y una empresa puede estar en ambos.
    pub adherida: bool,
    pub colaboradora: bool,
    /// El directorio no da calle: la posición es el centro del municipio.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub aprox: bool,
    /// Empresas a pocos metros comparten grupo: un solo haz en el mapa.
    pub grupo: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Directorio {
    pub fuente: String,
    #[serde(default)]
    pub fuente_colaboradoras: String,
    pub capturado: String,
    pub empresas: Vec<Empresa>,
}

/// El directorio usa 25 sectores, varios casi iguales. Para el color bastan nueve familias.
pub const FAMILIAS: [&str; 9] = [
    "Servicios profesionales",
    "Tecnología y telecomunicaciones",
    "Comercio y distribución",
    "Ingeniería e industria",
    "Turismo, cultura y deporte",
    "Finanzas y seguros",
    "Salud",
    "Medios y publicidad",
    "Energía, campo y logística",
];

pub fn familia(sector: &str) -> usize {
    let s = crate::texto::normalizar(sector);
    let tiene = |l: &[&str]| l.iter().any(|p| s.contains(p));
    if tiene(&["telecom", "tecnolog"]) {
        1
    } else if tiene(&["comercio", "agroaliment"]) {
        2
    } else if tiene(&["ingenieria y constr", "industria y manu", "inmobil"]) {
        3
    } else if tiene(&["turismo", "deporte", "eventos", "restaura"]) {
        4
    } else if tiene(&["financ"]) {
        5
    } else if tiene(&["salud"]) {
        6
    } else if tiene(&["medios", "imprenta"]) {
        7
    } else if tiene(&["energia", "logist", "mineria", "agricul", "maritim", "ambiental"]) {
        8
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn familias() {
        assert_eq!(familia("Tecnología e Información"), 1);
        assert_eq!(familia("Servicios Financieros y Seguros"), 5);
        assert_eq!(familia("Servicios Profesionales y Técnicos"), 0);
        assert_eq!(familia("Minería"), 8);
        assert_eq!(familia("Educación y Capacitación"), 0);
    }
}
